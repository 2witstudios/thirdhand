//! The person types in one window of an app while we work in another window of the same app: Chrome, Safari, and the form. Every key
//! of theirs has to reach their window. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test two -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod agents;
#[path = "dialogs.rs"]
mod dialogs;
#[path = "draws.rs"]
mod draws;
#[path = "ended.rs"]
mod ended;
mod form;
#[path = "moves.rs"]
mod moves;
#[path = "ours.rs"]
mod ours;
mod placed;
#[path = "tab.rs"]
mod tab;
#[path = "waits.rs"]
mod waits;
mod who;

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGMouseButton,
};
use placed::placed;
use serde_json::{Value, json};

/// The window we work in. It tells each key it gets, and each time it gets or loses the keyboard.
const OURS: &str = r#"<!doctype html><title>Ours</title><input aria-label=City><textarea aria-label=Note></textarea>
<div contenteditable role=textbox aria-label=Letter style="border:1px solid;height:30px"></div>
<button onclick="tell('did Buy')">Buy</button><button onclick="document.querySelector('input').focus()">Seek</button>
<button onclick="document.querySelector('textarea').focus()">Aside</button><label for=town>Town</label><input id=town aria-label=Place>
<button onclick="document.querySelector('dialog').show()">Asks</button><dialog><input autofocus aria-label=Inner><button onclick="this.parentNode.close()">Shut</button></dialog><label><input type=checkbox>News</label>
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
    Call { caller: who::agent(1), person: &Nobody, cancelled: &|| false }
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
    if !flags.is_empty() {
        // The hand lets go of Command, or macOS has it held from here on, and the hands take the person for busy (run 52245290587).
        let event = CGEvent::new_keyboard_event(source.as_deref(), 55, false);
        CGEvent::set_flags(event.as_deref(), CGEventFlags::empty());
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

/// Like the form's, but as long as a browser may take to open.
fn comes(page: &str) {
    let end = clock::now() + Duration::from_secs(40);
    let up = format!("{page} up");
    while !told().contains(&up) {
        assert!(clock::now() < end, "the page didn't come: {page}");
        pause(50);
    }
}

const KEYS: [(&str, u16, &str); 3] = [("letters", 14, "e"), ("Return", 36, "Enter"), ("Space", 49, "Space")];

/// Each step while they type each kind of key, one every 40 ms. Gives how many went astray, by `theirs`: how many keys arrived in
/// their window, and what else there is to say. `window` is the middle of theirs.
fn tries(
    app: &str,
    window: CGPoint,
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
            // One before anything is done: the test itself has to be right. They click in their window first, as after a loss.
            let ready = (0..5).any(|_| {
                click(window);
                pause(300);
                let had = theirs(web, code);
                key(code, CGEventFlags::empty());
                pause(300);
                theirs(web, code) == had + 1
            });
            assert!(
                ready,
                "their key doesn't reach their window: {:?}",
                all().iter().rev().take(5).collect::<Vec<_>>()
            );
            // What the engine takes for a person who pauses.
            pause(700);
            let (had, was) = (theirs(web, code), all().len());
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
            let got = theirs(web, code) - had;
            let (lost, since) = (sent - got.min(sent), all().split_off(was));
            let theirs = |t: &&String| !t.starts_with("theirs key") && !t.ends_with("in Second");
            let mut rest: Vec<_> = since.iter().filter(theirs).cloned().collect();
            rest.dedup();
            println!(
                "{} {app}, {step}, {name}: {lost} of {sent} not in their window, {took:.0?}, {:?}, {rest:?}",
                if lost == 0 { "ok    " } else { "ASTRAY" },
                out.receipts
            );
            astray += lost;
        }
    }
    println!("{} {app}: {astray} keys astray", if astray == 0 { "ok    " } else { "FAILED" });
    astray
}

/// They click into their window just as a key of ours goes out to ours. How often it ends up in theirs, and whether we are told.
/// `at` are the middles of our window and of theirs, and `tabs` how many of our key arrived in each.
fn gap(app: &str, field: &str, at: [CGPoint; 2], tabs: impl Fn() -> [usize; 2]) {
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let ours = || {
        click(at[0]);
        // Sooner than that the window counts as theirs.
        pause(2200);
        engine.act(&call(), app, &json!([{"do": "click", "target": field}]));
        // The engine wants a person who pauses.
        pause(1200);
    };
    let press = || engine.act(&call(), app, &json!([{"do": "press", "target": "tab"}]));
    // How long after the call began it arrives, if they do nothing.
    let mut takes = Vec::new();
    for _ in 0..5 {
        ours();
        let (had, from) = (tabs()[0], clock::now());
        let out = std::thread::scope(|all| {
            let out = all.spawn(press);
            while tabs()[0] == had && clock::now().since(from) < Duration::from_secs(2) {
                pause(1);
            }
            takes.push(clock::now().since(from).as_millis() as i64);
            out.join().unwrap()
        });
        println!("       {app}: undisturbed after {:?} ms, {:?}", takes.last(), out.receipts);
    }
    takes.sort_unstable();
    if takes[0] >= 2000 {
        return println!("       GAP {app}: no key of ours goes there, so none can go astray");
    }
    let (middle, mut landed, mut told) = (takes[2], [0; 2], 0);
    for n in (-45..15).step_by(5) {
        ours();
        let had = tabs();
        let out = std::thread::scope(|all| {
            let out = all.spawn(press);
            // The button goes down 20 ms after this click begins.
            pause((middle + n - 20).max(0) as u64);
            click(at[1]);
            out.join().unwrap()
        });
        pause(400);
        let now = tabs();
        let went = [now[0] - had[0], now[1] - had[1]];
        landed = [landed[0] + went[0], landed[1] + went[1]];
        let said = &out.receipts;
        println!("       {app}: clicked {n} ms from it: ours {}, THEIRS {}, {said:?}", went[0], went[1]);
        told += usize::from(went[1] > 0 && !format!("{:?}", out.receipts).contains("Confirmed"));
    }
    println!(
        "       GAP {app}: of 12 keys {} in our window, {} in THEIRS, of which {told} not called confirmed",
        landed[0], landed[1]
    );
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
    // One of an earlier test would be taken for this one.
    ended::ended(app);
    if app == "Safari" {
        // Its first window comes late on macOS 26, and it takes no page before.
        assert!(Command::new("open").args(["-a", app]).status().unwrap().success());
        pause(6000);
    }
    show("ours", &[]);
    comes("ours");
    pause(2000);
    if app == "Safari" {
        // A new window by its key, and the page goes there.
        key(45, CGEventFlags::MaskCommand);
        pause(2000);
    }
    show("theirs", &["--new-window"]);
    comes("theirs");
    let pid = form::wait("the browser in front", form::front);
    let own = placed(pid, "Ours", 0.0);
    let window = placed(pid, "Theirs", 505.0);
    pause(2000);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let shows = form::wait("our page", || {
        let look = engine.look(&call(), Some(app), None, None).text;
        look.contains("\"City\"").then_some(look)
    });
    println!("       our page is there: {} lines", shows.lines().count());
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
    if std::env::var_os("THIRDHAND_MOVES").is_some() {
        // The rest of it is in the branch's own run.
        moves::measured(app, &engine, [own, window]);
        return 0;
    }
    let wrong = tab::tab(app, window);
    let astray = wrong + tries(app, window, &steps, theirs, told);
    let refused = app == "Safari" && waits::safari(&engine, window);
    let tabs = |who: &str| told().iter().filter(|t| t.starts_with(&format!("{who} key Tab "))).count();
    gap(app, "City", [own, window], || [tabs("ours"), tabs("theirs")]);
    astray + usize::from(refused)
}

fn native() -> usize {
    let folder = std::env::temp_dir().join(format!("thirdhand-two-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let form = form::open(&folder, 0);
    let asked = Command::new("kill").args(["-USR1", &form.run.to_string()]).status().unwrap();
    assert!(asked.success());
    form::wait("two windows", || form.told().iter().any(|t| t == "two windows").then_some(()));
    // macOS 15 doesn't always let an app come forward by itself, so they click in it.
    let window = placed(form.run, "Second", 620.0);
    // It lies over the form's first window.
    placed::tell(&placed::window(form.theirs, "Someone"), "AXMinimized", true);
    pause(1000);
    click(window);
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
    let astray = tries("Contract", window, &steps, theirs, || form.told());
    let ours = placed(form.run, "Contract", 0.0);
    let tabs = |title| form.told().iter().filter(|t| **t == format!("key 48 in {title}")).count();
    gap("Contract", "Name", [ours, window], || [tabs("Contract"), tabs("Second")]);
    astray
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
        let each: [(&str, Try); 7] = [
            ("whose window it is", Box::new(ours::windows)),
            ("two agents in one window", Box::new(agents::both)),
            ("an app that draws its text", Box::new(draws::first_return)),
            ("real dialogs", Box::new(dialogs::real)),
            ("the form", Box::new(native)),
            ("Google Chrome", Box::new(move || browser("Google Chrome", port))),
            ("Safari", Box::new(move || browser("Safari", port))),
        ];
        let only = std::env::var("THIRDHAND_ONLY").unwrap_or_default();
        let failed =
            each.iter().filter(|(name, _)| only.is_empty() || only.contains(name)).filter(|(name, one)| {
                let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(one));
                if done.is_err() {
                    println!("FAILED {name} couldn't be tried");
                }
                if ["Google Chrome", "Safari"].contains(name) {
                    let _ = Command::new("pkill").args(["-x", name]).status();
                }
                !matches!(done, Ok(0))
            });
        let failed = failed.count();
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}
