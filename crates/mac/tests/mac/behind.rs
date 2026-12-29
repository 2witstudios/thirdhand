//! What is true behind a lock: a yes that comes once the screen is locked, a text that the app changes by itself, and a sheet or a dialog
//! that opens there. The form writes down its own state, so what thirdhand reads is held against that and not against itself.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::hands::Moment;
use engine::rules::{Caller, Level};
use engine::{Call, Engine};
use mac_hands::clock;
use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CGPoint, CGSize};
use serde_json::json;

use super::form::{self, Form};
use super::{call, state as now};

/// Says yes to everything, after `first` was done.
struct Yes<'a> {
    asked: AtomicUsize,
    first: &'a (dyn Fn() + Sync),
}

impl Ask for Yes<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.asked.fetch_add(1, Ordering::SeqCst);
        println!("       asked: {:?} {}", question.risk, question.what);
        (self.first)();
        Said::Once
    }
}

pub(crate) type Kept = CFRetained<AXUIElement>;

pub(crate) fn get(el: &AXUIElement, what: &'static str) -> Result<CFRetained<CFType>, String> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: `out` is ours to write to, and what it is given belongs to us.
    unsafe {
        let error = el.copy_attribute_value(&CFString::from_static_str(what), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)).ok_or(format!("{error:?}"))
    }
}

pub(crate) fn text(el: &AXUIElement, what: &'static str) -> Result<String, String> {
    get(el, what).map(|v| v.downcast_ref::<CFString>().map_or("no text".to_owned(), ToString::to_string))
}

pub(crate) fn list(el: &AXUIElement, what: &'static str) -> Result<Vec<Kept>, String> {
    let all: CFRetained<CFArray> = get(el, what)?.downcast().map_err(|_| "no list".to_owned())?;
    // SAFETY: Accessibility gives a list of elements for the two names this is asked with.
    let all: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(all) };
    Ok(all.iter().collect())
}

fn app(form: &Form) -> Kept {
    // SAFETY: takes any number.
    unsafe { AXUIElement::new_application(form.run as i32) }
}

/// Puts an app's windows there, 560 wide and 480 high.
pub(crate) fn place(pid: u32, x: f64) {
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(pid as i32) };
    let (mut at, mut size) = (CGPoint { x, y: 60.0 }, CGSize { width: 560.0, height: 480.0 });
    // SAFETY: a point and a size, each with the kind that says so.
    let (at, size) = unsafe {
        (
            AXValue::new(AXValueType::CGPoint, NonNull::from(&mut at).cast()).unwrap(),
            AXValue::new(AXValueType::CGSize, NonNull::from(&mut size).cast()).unwrap(),
        )
    };
    for window in list(&app, "AXWindows").unwrap_or_default() {
        // SAFETY: these names take just these kinds.
        let said = unsafe {
            [
                window.set_attribute_value(&CFString::from_static_str("AXSize"), &size),
                window.set_attribute_value(&CFString::from_static_str("AXPosition"), &at),
            ]
        };
        println!("       {pid} put at {x}: {said:?}");
    }
}

/// Has an app's windows go into the Dock, or come out again.
pub(crate) fn minimise(pid: u32, yes: &CFBoolean) {
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(pid as i32) };
    for window in list(&app, "AXWindows").unwrap_or_default() {
        // SAFETY: a yes or no is what this name takes.
        let error = unsafe { window.set_attribute_value(&CFString::from_static_str("AXMinimized"), yes) };
        println!(
            "       minimised {}: {error:?}, now {:?}",
            yes.as_bool(),
            get(&window, "AXMinimized").map(|v| v.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
        );
    }
}

/// The form's button of this name, found while nothing is locked.
pub(crate) fn button(form: &Form, name: &str) -> Option<Kept> {
    let mut open = list(&app(form), "AXWindows").ok()?;
    while let Some(el) = open.pop() {
        if text(&el, "AXRole").as_deref() == Ok("AXButton") && text(&el, "AXTitle").as_deref() == Ok(name) {
            return Some(el);
        }
        open.extend(list(&el, "AXChildren").unwrap_or_default());
    }
    None
}

/// Presses it as macOS lets any program do, without a line of thirdhand's: does the app hear it?
pub(crate) fn press(form: &Form, state: &str, kept: Option<&Kept>) {
    let Some(kept) = kept else { return println!("RESULT {state}: no button was kept") };
    let (told, from) = (form.told().len(), clock::now());
    // SAFETY: a name goes in and an error comes out.
    let error = unsafe { kept.perform_action(&CFString::from_static_str("AXPress")) };
    let took = since(from);
    std::thread::park_timeout(Duration::from_secs(1));
    let (heard, name) = (form.told().split_off(told), text(kept, "AXTitle"));
    println!(
        "RESULT {state}: a press on the button found before: {error:?}, {took}, the form heard {heard:?}, its name now {name:?}"
    );
}

/// Other kinds of app: what a look gives, and what macOS says of their windows. Only how much was read is written down, and how it begins.
pub(crate) fn others(engine: &Engine, state: &str, apps: &[(&str, u32)]) {
    for (name, pid) in apps {
        let from = clock::now();
        let out = engine.look(&call(), Some(name), None, None);
        let took = since(from);
        // SAFETY: takes any number.
        let app = unsafe { AXUIElement::new_application(*pid as i32) };
        let windows = list(&app, "AXWindows").map(|w| w.len());
        let begins: String = out.text.replace('\n', " / ").chars().take(120).collect();
        println!(
            "RESULT {state}: {name} ({pid}): {took}, failed {}, {} lines, macOS says {windows:?} windows: {begins}",
            out.failed,
            out.text.lines().count()
        );
    }
}

/// How long after `from` the form can be read again.
pub(crate) fn again(engine: &Engine, state: &str, from: Moment) {
    let end = from + Duration::from_secs(15);
    let mut first = None;
    while clock::now() < end {
        let out = engine.look(&call(), Some("Contract"), None, None);
        if out.text.contains("\"Go\"") {
            return println!(
                "RESULT {state}: the form is read again after {}; before that: {first:?}",
                since(from)
            );
        }
        first.get_or_insert(out.text.replace('\n', " / "));
    }
    println!("RESULT {state}: not read again within 15 s: {first:?}");
}

/// The form's label that says "Ready", found while nothing is locked. Its window is given too.
pub(crate) fn keep(form: &Form) -> Option<(Kept, Kept)> {
    let window = list(&app(form), "AXWindows").ok()?.into_iter().next()?;
    let mut open = vec![window.clone()];
    while let Some(el) = open.pop() {
        if text(&el, "AXRole").as_deref() == Ok("AXStaticText")
            && text(&el, "AXValue").is_ok_and(|v| ["Ready", "Went"].contains(&v.as_str()))
        {
            return Some((window, el));
        }
        open.extend(list(&el, "AXChildren").unwrap_or_default());
    }
    None
}

/// Tells the form to do something by itself, and gives what it wrote down of it.
fn tell(form: &Form, what: &str) -> String {
    let from = form.told().len();
    form.tell(what);
    let end = clock::now() + Duration::from_secs(5);
    loop {
        let new: Vec<_> = form.told().split_off(from);
        if new.iter().any(|l| l.starts_with("did ")) {
            return new.join(" | ");
        }
        if clock::now() > end {
            return format!("nothing of it in 5 s: {new:?}");
        }
        std::thread::park_timeout(Duration::from_millis(5));
    }
}

fn since(from: Moment) -> String {
    format!("{:.0?}", clock::now().since(from))
}

/// A step that is asked about. `first` is done while the question is open.
pub(crate) fn asked(engine: &Engine, form: &Form, name: &str, first: &(dyn Fn() + Sync)) {
    let person = Yes { asked: AtomicUsize::new(0), first };
    let call = Call { caller: Caller::at(Level::Ask), person: &person, cancelled: &|| false };
    let (told, from) = (form.told().len(), clock::now());
    let out = engine.act(&call, "Contract", &json!([{"do": "click", "target": "Go"}]));
    let took = since(from);
    std::thread::park_timeout(Duration::from_secs(1));
    let heard = form.told().split_off(told);
    println!(
        "RESULT {name}: asked {}, the form heard {heard:?}, said done {}, {took}, answer: {}",
        person.asked.load(Ordering::SeqCst),
        !out.failed,
        out.text.replace('\n', " / ")
    );
}

/// What the form says of itself, what a look says, and what macOS gives by a reference from before the lock and by a new one.
fn compare(engine: &Engine, form: &Form, name: &str, kept: Option<&(Kept, Kept)>) {
    println!("RESULT {name}: the form's own state: {}", tell(form, "state"));
    let from = clock::now();
    let out = engine.look(&call(), Some("Contract"), None, None);
    let (took, words) = (since(from), out.text.replace('\n', " / "));
    println!(
        "RESULT {name}: a look: {took}, failed {}, {}",
        out.failed,
        words.chars().take(1500).collect::<String>()
    );
    let from = clock::now();
    let windows =
        list(&app(form), "AXWindows").map(|w| w.iter().map(|w| text(w, "AXTitle")).collect::<Vec<_>>());
    println!("RESULT {name}: macOS, windows anew: {windows:?}, {}", since(from));
    if let Some((window, label)) = kept {
        let from = clock::now();
        let (value, inside) = (text(label, "AXValue"), list(window, "AXChildren"));
        let inside = inside.map(|c| c.iter().map(|c| text(c, "AXRole")).collect::<Vec<_>>());
        println!(
            "RESULT {name}: macOS, by the reference from before: label {value:?}, in the window {inside:?}, {}",
            since(from)
        );
    }
}

/// The form changes and opens things by itself, and each time what can be read is held against its own word.
pub(crate) fn changes(engine: &Engine, form: &Form, state: &str, kept: Option<&(Kept, Kept)>) {
    println!("\n==== by itself, {state}: {}", now());
    asked(engine, form, &format!("{state}, a step that is asked about"), &|| ());
    for n in 0..3 {
        println!("       {}", tell(form, &format!("value {state} {n}")));
        compare(engine, form, &format!("{state}, value {n}"), kept);
    }
    for what in ["sheet", "alert"] {
        println!("       {}", tell(form, what));
        compare(engine, form, &format!("{state}, {what} open"), kept);
        asked(engine, form, &format!("{state}, a step while the {what} is open"), &|| ());
        println!("       {}", tell(form, "close"));
        compare(engine, form, &format!("{state}, {what} closed"), kept);
    }
    println!("       {}; {}", tell(form, "value Ready"), form::in_front().replace('\n', " "));
}
