//! The person types in one window of an app while we work in another window of the same app: Chrome, Safari, and the form. Every key
//! of theirs has to reach their window. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test two -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGMouseButton, CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGWindowBounds, kCGWindowLayer,
};
use serde_json::{Value, json};

/// The window we work in. It tells each key it gets, and each time it gets or loses the keyboard.
const OURS: &str = r#"<!doctype html><title>Ours</title><input aria-label=City><textarea aria-label=Note></textarea>
<div contenteditable role=textbox aria-label=Letter style="border:1px solid;height:30px"></div>
<button onclick="tell('did Buy')">Buy</button><label><input type=checkbox>News</label>
<div role=radiogroup aria-label=Size><label><input type=radio name=s>Small</label><label><input type=radio name=s>Large</label></div>
<input type=range aria-label=Volume><div role=button tabindex=0 onclick="tell('did Bare')">Bare</div><script>WHO='ours';TELL</script>"#;
/// The window the person types in.
const THEIRS: &str = r#"<!doctype html><title>Theirs</title><textarea autofocus aria-label=Mine style="width:95vw;height:90vh"></textarea><script>WHO='theirs';TELL
document.querySelector('textarea').focus()</script>"#;
const TELL: &str = r#"let n=0;function tell(s){new Image().src='/told?'+encodeURIComponent(WHO+' '+s)+'&'+(++n)}
addEventListener('keydown',e=>tell('key '+(e.key==' '?'Space':e.key)+' in '+(document.activeElement.ariaLabel||document.activeElement.tagName)),true);
addEventListener('focus',()=>tell('has the keyboard'));addEventListener('blur',()=>tell('lost the keyboard'));tell('up');"#;

static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn told() -> Vec<String> {
    TOLD.lock().unwrap().clone()
}

fn answer(mut to: TcpStream) {
    let mut asked = String::new();
    let _ = BufReader::new(&to).read_line(&mut asked);
    if let Some(what) = asked.split("/told?").nth(1).and_then(|a| a.split('&').next()) {
        TOLD.lock().unwrap().push(what.replace("%20", " "));
    }
    let page = if asked.contains("/theirs") { THEIRS } else { OURS };
    let page = page.replace("TELL", TELL);
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
    let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{page}", page.len());
}

fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        at.incoming().flatten().for_each(|to| drop(std::thread::spawn(move || answer(to))));
    });
    port
}

struct Nobody;

impl Ask for Nobody {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::No
    }
}

fn call() -> Call<'static> {
    Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false }
}

fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

/// The key as from the hardware.
fn key(code: u16, flags: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::set_flags(event.as_deref(), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    }
}

fn click(at: CGPoint) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for kind in [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
        let event = CGEvent::new_mouse_event(source.as_deref(), kind, at, CGMouseButton::Left);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        pause(20);
    }
}

/// The middle of the ordinary window that lies on top.
fn middle_of_the_top() -> CGPoint {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: names that the system defines and never changes.
    let (layer, bounds) = unsafe { (kCGWindowLayer, kCGWindowBounds) };
    let ordinary = |w: &CFRetained<CFDictionary<CFString, CFType>>| {
        w.get(layer).and_then(|l| l.downcast_ref::<CFNumber>()?.as_i64()) == Some(0)
    };
    let top = all.iter().find(ordinary).expect("a window").get(bounds).unwrap();
    let mut at = CGRect::default();
    // SAFETY: a dictionary that the system made of a rectangle, and a place of ours to write to.
    assert!(unsafe { CGRectMakeWithDictionaryRepresentation(top.downcast_ref(), &raw mut at) });
    CGPoint::new(at.origin.x + at.size.width / 2.0, at.origin.y + at.size.height / 2.0)
}

const KEYS: [(&str, u16, &str); 3] = [("letters", 14, "e"), ("Return", 36, "Enter"), ("Space", 49, "Space")];

/// Each step while they type each kind of key, one every 40 ms. Gives how many went astray, by `theirs`: how many keys arrived in
/// their window, and what else there is to say.
fn tries(
    app: &str,
    steps: &[Value],
    theirs: impl Fn(&str, u16) -> usize,
    all: impl Fn() -> Vec<String>,
) -> usize {
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let look = engine.look(&call(), Some(app), None, None);
    println!("{}", look.text.lines().map(|l| format!("       {l}\n")).collect::<String>());
    let mut astray = 0;
    for step in steps {
        for (name, code, web) in KEYS {
            // One before anything is done: the test itself has to be right.
            let (had, was) = (theirs(web, code), all().len());
            key(code, CGEventFlags::empty());
            form::wait("their key in their window", || (theirs(web, code) == had + 1).then_some(()));
            let done = Arc::new(AtomicBool::new(false));
            let hand = std::thread::spawn({
                let done = done.clone();
                move || {
                    let mut sent = 0;
                    while !done.load(SeqCst) || sent < 10 {
                        key(code, CGEventFlags::empty());
                        sent += 1;
                        pause(40);
                    }
                    sent
                }
            });
            pause(100);
            let from = clock::now();
            let out = engine.act(&call(), app, &json!([step]));
            let took = clock::now().since(from);
            pause(200);
            done.store(true, SeqCst);
            let sent = hand.join().unwrap();
            pause(400);
            let theirs_got = || theirs(web, code);
            let got = theirs_got() - had - 1;
            let (lost, since) = (sent - got.min(sent), all().split_off(was));
            let elsewhere = |t: &&String| !t.starts_with("theirs key") && !t.ends_with("in Second");
            let mut rest: Vec<_> = since.iter().filter(elsewhere).cloned().collect();
            rest.dedup();
            println!(
                "{} {app}, {step}, {name}: {lost} of {sent} not in their window, {took:.0?}, {:?}, {rest:?}",
                if lost == 0 { "ok    " } else { "ASTRAY" },
                out.receipts
            );
            astray += lost;
            // How long they go on going astray, if nobody does anything about it.
            if lost > 0 {
                let (from, most) = (clock::now(), if name == "letters" { 8000 } else { 2000 });
                let arrives = || {
                    let had = theirs_got();
                    key(code, CGEventFlags::empty());
                    pause(250);
                    theirs_got() > had
                };
                while !arrives() && clock::now().since(from) < Duration::from_millis(most) {}
                let end = clock::now().since(from);
                let back = if end < Duration::from_millis(most) { "are back" } else { "are still astray" };
                println!(
                    "       {app}, {step}, {name}: they {back} {:.1?} after the call",
                    end + Duration::from_millis(600)
                );
                // As they would themselves: with a click in their window, which lies on top.
                click(middle_of_the_top());
                pause(500);
            }
        }
    }
    println!("{} {app}: {astray} keys astray", if astray == 0 { "ok    " } else { "FAILED" });
    astray
}

fn browser(app: &str, port: u16) -> usize {
    let show = |page: &str, more: &[&str]| {
        let mut open = Command::new("open");
        open.args(["-a", app]);
        let page = format!("http://127.0.0.1:{port}/{page}");
        if app == "Safari" {
            open.arg(page);
        } else {
            let home = std::env::temp_dir().join(format!("thirdhand-two-{port}"));
            open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
            open.arg(format!("--user-data-dir={}", home.display())).args(more).arg(page);
        }
        assert!(open.status().unwrap().success());
    };
    TOLD.lock().unwrap().clear();
    show("ours", &[]);
    form::wait("our page", || told().iter().any(|t| t == "ours up").then_some(()));
    pause(2000);
    if app == "Safari" {
        // A new window by its key, and the page goes there.
        key(45, CGEventFlags::MaskCommand);
        pause(2000);
    }
    show("theirs", &["--new-window"]);
    form::wait("their page", || told().iter().any(|t| t == "theirs up").then_some(()));
    pause(2000);
    let steps = [
        json!({"do": "click", "target": "City"}),
        json!({"do": "type", "target": "City", "text": "Oslo"}),
        json!({"do": "type", "target": "Note", "text": "Two words"}),
        json!({"do": "type", "target": "Letter", "text": "Dear Ada"}),
        json!({"do": "press", "target": "tab"}),
        json!({"do": "click", "target": "Buy"}),
        json!({"do": "click", "target": "News"}),
        json!({"do": "click", "target": "Large"}),
        json!({"do": "type", "target": "Volume", "text": "70"}),
        json!({"do": "click", "target": "Bare"}),
    ];
    let theirs =
        |web: &str, _| told().iter().filter(|t| t.starts_with(&format!("theirs key {web} "))).count();
    tries(app, &steps, theirs, told)
}

fn native() -> usize {
    let folder = std::env::temp_dir().join(format!("thirdhand-two-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let form = form::open(&folder, 0);
    let asked = Command::new("kill").args(["-USR1", &form.run.to_string()]).status().unwrap();
    assert!(asked.success());
    form::wait("two windows", || form.told().iter().any(|t| t == "two windows").then_some(()));
    form::wait("the form in front", || (form::front() == Some(form.run)).then_some(()));
    pause(1000);
    let steps = [
        json!({"do": "click", "target": "Name"}),
        json!({"do": "type", "target": "Name", "text": "Ada"}),
        json!({"do": "click", "target": "News"}),
        json!({"do": "click", "target": "Go"}),
        json!({"do": "type", "target": "Volume", "text": "70"}),
        json!({"do": "choose", "target": "Plan", "text": "Team"}),
        json!({"do": "choose", "target": "Quick", "text": "Business"}),
        json!({"do": "menu", "target": "File > Export > As text"}),
    ];
    let theirs =
        |_: &str, code| form.told().iter().filter(|t| **t == format!("key {code} in Second")).count();
    tries("Contract", &steps, theirs, || form.told())
}

type Try = Box<dyn Fn() -> usize>;

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens windows and takes the front. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens windows: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let port = serve();
        let each: [(&str, Try); 3] = [
            ("the form", Box::new(native)),
            ("Google Chrome", Box::new(move || browser("Google Chrome", port))),
            ("Safari", Box::new(move || browser("Safari", port))),
        ];
        let failed = each.iter().filter(|(name, one)| {
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(one));
            if done.is_err() {
                println!("FAILED {name} couldn't be tried");
            }
            !matches!(done, Ok(0))
        });
        let failed = failed.count();
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}
