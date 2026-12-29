//! Measuring only: by macOS's own calls, where a browser says its cursor is, and with which error if it doesn't.
use std::process::Command;
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits};
use hands::{Action, App, Control, Role};
use mac_hands::Mac;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFBoolean, CFEqual, CFHash, CFRetained, CFString, CFType};

use serde_json::{Value, json};

use super::{act, named, until};

struct Nobody;
impl Ask for Nobody {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::Once
    }
}

#[allow(dead_code)]
#[path = "raw.rs"]
mod raw;

fn get(el: &AXUIElement, name: &'static str) -> (String, Option<CFRetained<CFType>>) {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    let (error, value) = unsafe {
        let error = el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
        (error, NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)))
    };
    (format!("{error:?}"), value)
}

fn focused(what: &str, el: &AXUIElement) {
    let (error, value) = get(el, "AXFocusedUIElement");
    let role = value.and_then(|v| v.downcast::<AXUIElement>().ok()).map(|at| {
        let (e, role) = get(&at, "AXRole");
        format!("{e} {:?} {:?}", role.and_then(|r| Some(r.downcast_ref::<CFString>()?.to_string())), raw::title(&at))
    });
    println!("       PROBE   {what}: {error}, {role:?}");
}

fn all(what: &str, pid: i32) {
    std::thread::park_timeout(Duration::from_millis(600));
    println!("       PROBE {what}");
    // SAFETY: takes any number, and the other takes none.
    let (whole, all) = unsafe { (AXUIElement::new_application(pid), AXUIElement::new_system_wide()) };
    focused("the app", &whole);
    focused("the whole system", &all);
    if let Some(window) = get(&whole, "AXFocusedWindow").1.and_then(|w| w.downcast::<AXUIElement>().ok()) {
        focused("its window", &window);
    }
}

/// Whether what has the cursor is the same thing to macOS as what is found by walking there, and the same each time it is asked.
fn same(found: &AXUIElement, pid: i32) {
    // SAFETY: takes any number.
    let whole = unsafe { AXUIElement::new_application(pid) };
    let of = |el: &AXUIElement| {
        let mut at = 0;
        // SAFETY: the place is ours to write to.
        let error = unsafe { el.pid(NonNull::from(&mut at)) };
        (CFHash(Some(el)), at == pid, format!("{error:?}"))
    };
    let mut before: Option<CFRetained<AXUIElement>> = None;
    println!("       PROBE   found by walking (hash, of the browser's own process): {:?}", of(found));
    for _ in 0..3 {
        let on = get(&whole, "AXFocusedUIElement").1.and_then(|v| v.downcast::<AXUIElement>().ok());
        let Some(on) = on else { continue };
        let last = before.as_ref().map(|b| CFEqual(Some(b), Some(&on)));
        println!(
            "       PROBE   with the cursor: {:?}, the one found: {}, the one told before: {last:?}",
            of(&on),
            CFEqual(Some(found), Some(&on))
        );
        before = Some(on);
    }
}

/// The same by thirdhand's own reads.
fn reads(mac: &Mac, app: &App) {
    for _ in 0..3 {
        let view = until(mac, app, "the page", |v| named(v, "Here").is_some());
        let here = named(&view, "Here").unwrap();
        println!(
            "       PROBE   thirdhand's read: the field is {:?}, the cursor {:?}, among what it read: {}",
            here.id,
            view.focus,
            view.controls.iter().any(|c| Some(c.id) == view.focus)
        );
    }
}

/// What the agent hears of one step, and what the field holds then.
fn step(browser: &str, mac: &Mac, app: &App, steps: Value) {
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let call = Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false };
    let out = engine.act(&call, &app.run.to_string(), &steps);
    std::thread::park_timeout(Duration::from_millis(500));
    let view = until(mac, app, "the page", |v| named(v, "Here").is_some() || v.controls.iter().any(|c| c.role == Role::Area));
    let area = view.controls.iter().find(|c| c.role == Role::Area).map(|c| c.line());
    println!("       PROBE {browser}, step {steps}: {:?}; then {area:?}", out.receipts);
}

pub(super) fn tries(browser: &str, mac: &Mac, app: &App, page: &dyn Fn(&str)) {
    let pid = i32::try_from(app.run).unwrap();
    let view = until(mac, app, "the page", |v| named(v, "Here").is_some());
    all(&format!("{browser}: a page just opened"), pid);
    println!("       PROBE set: {:?}", act(mac, app, &view, Action::Focus(named(&view, "Here").unwrap())));
    all(&format!("{browser}: the cursor put into the page's field"), pid);
    if let Some(area) = raw::find(pid, "AXTextArea", "Here") {
        let (error, on) = get(&area, "AXFocused");
        let on = on.and_then(|v| Some(v.downcast_ref::<CFBoolean>()?.as_bool()));
        println!("       PROBE   the text area itself: {error} {on:?}");
        same(&area, pid);
    }
    reads(mac, app);
    for key in ["a", "return", "escape", "cmd+a", "delete"] {
        step(browser, mac, app, json!([{"do": "click", "target": "Here"}, {"do": "press", "target": key}]));
    }
    step(browser, mac, app, json!([{"do": "type", "target": "Here", "text": "typed"}]));
    assert!(Command::new("open").args(["-a", "TextEdit"]).status().unwrap().success());
    all(&format!("{browser}: behind another app"), pid);
    assert!(Command::new("open").args(["-a", browser]).status().unwrap().success());
    page("other");
    let view = until(mac, app, "another page", |v| !v.loading && named(v, "Buy").is_some());
    let bar = view.controls.iter().find(|c| c.role.writes() && !c.in_page()).cloned();
    println!("       PROBE set {:?}: {:?}", bar.as_ref().map(|c| c.line()), bar.map(|c| act(mac, app, &view, Action::Focus(c))));
    all(&format!("{browser}: the cursor put into the address bar"), pid);
    let view = until(mac, app, "another page", |v| named(v, "Buy").is_some());
    let is = |c: &&Control| c.role.acts() && (c.label.contains("Photo") || c.label == "no file selected");
    let photo = view.controls.iter().find(is).expect("the button for a file").clone();
    println!("       PROBE {:?}", act(mac, app, &view, Action::Press(photo)));
    let view = until(mac, app, "a file window", |v| named(v, "Cancel").is_some());
    all(&format!("{browser}: a window for files"), pid);
    println!("       PROBE {:?}", act(mac, app, &view, Action::Press(named(&view, "Cancel").unwrap())));
}
