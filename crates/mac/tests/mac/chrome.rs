//! One opening of Chrome, as an agent would ask for it. It opens a window, so it runs on hosted machines only.
//! With `WAY` and `THEIRS` set, someone types into the app with that process number meanwhile, and Chrome's window
//! opens in their first pause.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level};
use engine::table::Table;
use hands::{Action, Control, Hands, LONGEST_CALL, Role, Scope, View};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_core_graphics::{
    CGEvent, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
};
use objc2_foundation::{NSArray, NSString, NSURL};

/// A line with the time in seconds since 1970, so that it can be laid beside what others saw.
fn say(what: &str) {
    println!("{:.4} {what}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64());
}

pub(crate) fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens Chrome. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens a browser: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let ok = std::panic::catch_unwind(|| match std::env::var("WAY") {
            Ok(way) if std::env::var("THEIRS").is_ok() => typing(&way),
            Ok(way) if way == "reads" => reads(&std::env::var("PRESS").unwrap_or_default()),
            Ok(way) => comes_up(&way),
            Err(_) => open(),
        }).is_ok();
        std::process::exit(i32::from(!ok));
    });
    front::turn(main);
}

fn open() {
    std::thread::park_timeout(Duration::from_millis(300));
    let mac = Mac::default();
    let app = mac.find("Google Chrome").expect("Chrome is installed");
    assert!(!app.running, "it is running already");
    let mut last = front::now();
    let nothing = View::default();
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let case = Case {
        app,
        action: Action::Start(None),
        view: &nothing,
        marked: false,
        stood: false,
        gone: &[],
        now: clock::now(),
    };
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
    say(&format!("open it; the record: {last:?}"));
    let done = mac.act(permit, clock::now() + LONGEST_CALL);
    say(&format!("answered {done:?}"));
    let end = clock::now() + Duration::from_secs(13);
    while clock::now() < end {
        let now = front::now();
        if now != last {
            say(&format!("the record: {now:?}"));
            last = now;
        }
        std::thread::park_timeout(Duration::from_millis(5));
    }
    say("the end");
}

/// Has the hands start Chrome, or open a file in it.
fn start(mac: &Mac, file: Option<String>) {
    let app = mac.find("Google Chrome").expect("Chrome is installed");
    let nothing = View::default();
    let table = Table::new(Caller::at(Level::Full), Vec::new());
    let action = Action::Start(file);
    let case = Case { app, action, view: &nothing, marked: false, stood: false, gone: &[], now: clock::now() };
    let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
    say(&format!("answered {:?}", mac.act(permit, clock::now() + LONGEST_CALL)));
}

/// Starts Chrome without a window. The hands can't: they give an app no arguments.
fn start_without_window() {
    let app = NSURL::fileURLWithPath(&NSString::from_str("/Applications/Google Chrome.app"));
    let how = NSWorkspaceOpenConfiguration::configuration();
    how.setActivates(false);
    how.setArguments(&NSArray::from_retained_slice(&[NSString::from_str("--no-startup-window")]));
    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(&app, &how, None);
}

/// Chrome, once it runs.
fn chrome(mac: &Mac) -> Option<u64> {
    mac.find("Google Chrome").filter(|a| a.running).map(|a| a.run)
}

fn process(run: u64) -> Option<objc2::rc::Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(i32::try_from(run).ok()?)
}

/// What the witness's person types, and how long they rest: the same seed, the same rhythm.
#[path = "../../../../proof/witness/src/plan.rs"]
#[allow(dead_code, unreachable_pub, clippy::cast_possible_wrap, clippy::pedantic)]
mod plan;

/// The keys from a to z. Each is pressed after the one before it, so that a lost one can be named.
const KEYS: [u16; 26] =
    [0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16, 6];

/// How long the person's keys are still before it is a pause.
const PAUSE: f64 = 1.0;

fn nap(ms: u64) {
    let end = std::time::Instant::now() + Duration::from_millis(ms);
    while let Some(left) = end.checked_duration_since(std::time::Instant::now()).filter(|l| !l.is_zero()) {
        std::thread::park_timeout(left);
    }
}

/// Types for as long as the program runs.
fn types(seed: u64) {
    let mut rng = plan::Rng::new(seed);
    let mut keys = (b'a'..=b'z').zip(KEYS).cycle();
    loop {
        if let plan::Task::Type(phrase) = plan::phrase(&mut rng) {
            for (_, before) in phrase {
                nap(before);
                let (letter, key) = keys.next().unwrap();
                say(&format!("key {}", letter as char));
                for down in [true, false] {
                    let event = CGEvent::new_keyboard_event(None, key, down).unwrap();
                    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
                    nap(5);
                }
            }
        }
        nap(plan::think(&mut rng));
    }
}

/// Since the last key, as macOS counts it.
fn still() -> f64 {
    CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, CGEventType::KeyDown)
}

/// Opens a page in Chrome while someone types, in their first pause: Chrome and its window at once, or, with the ways
/// `later` and `second`, only the window, once Chrome has started without one.
fn typing(way: &str) {
    let theirs: u64 = std::env::var("THEIRS").unwrap().parse().unwrap();
    let seed = std::env::var("SEED").unwrap().parse().unwrap();
    nap(300);
    let mac = Mac::default();
    std::thread::spawn(move || types(seed));
    nap(1500);
    assert!(still() < 3.0, "macOS doesn't count these keys");
    let mut last = front::now();
    assert_eq!(last.app, Some(theirs), "the person's app is not in front");
    say("asked for a page");
    if way != "today" {
        start_without_window();
        let done = || chrome(&mac).and_then(process).is_some_and(|p| p.isFinishedLaunching());
        while !done() {
            nap(2);
        }
        say("Chrome has finished starting");
    }
    while still() < PAUSE {
        nap(2);
    }
    say("a pause: its window");
    start(&mac, Some(std::env::var("PAGE").unwrap()));
    let end = clock::now() + Duration::from_secs(12);
    while clock::now() < end {
        let now = front::now();
        if now != last {
            say(&format!("the record: {now:?}"));
            last = now;
        }
        nap(2);
    }
    say("the end");
}

/// Has Chrome come up with nobody typing: as today, or its window later. With `PAGE`, for a page.
fn comes_up(way: &str) {
    nap(300);
    let mac = Mac::default();
    if way != "today" {
        start_without_window();
        while !chrome(&mac).and_then(process).is_some_and(|p| p.isFinishedLaunching()) {
            nap(2);
        }
        nap(1000);
    }
    start(&mac, std::env::var("PAGE").ok());
    nap(6000);
}

/// What an agent sees of Chrome's tabs, and whether it asks to bring pages back. Presses the control of this name, if there
/// is one.
fn reads(press: &str) {
    nap(300);
    let mac = Mac::default();
    let app = mac.find("Google Chrome").expect("Chrome is installed");
    // The words can stand beside it as well.
    let meant = |c: &Control| c.label == press && matches!(c.role, Role::Button | Role::Radio);
    // Chrome shows a page only some time after it was first read, so what is to be pressed may come late.
    let end = clock::now() + Duration::from_secs(20);
    let view = loop {
        match mac.read(&app, Scope::Whole, clock::now() + LONGEST_CALL) {
            Ok(view) if press.is_empty() || view.controls.iter().any(meant) => break view,
            Ok(view) if clock::now() >= end => {
                let labels: Vec<_> = view.controls.iter().map(|c| &c.label).collect();
                println!("no {press} in {labels:?}");
                break view;
            }
            Err(why) if press.is_empty() || clock::now() >= end => return println!("nothing read: {why:?}"),
            _ => nap(500),
        }
    };
    for c in &view.controls {
        let asks = c.role == Role::Button && c.label == "Restore";
        if c.role == Role::Tab {
            println!("tab {}{}", c.label, if c.selected { ", chosen" } else { "" });
        } else if asks {
            println!("asks Restore");
        }
        if meant(c) {
            let table = Table::new(Caller::at(Level::Full), Vec::new());
            let action = Action::Press(c.clone());
            let permit_app = &app;
            let app = app.clone();
            let case = Case { app, action, view: &view, marked: false, stood: false, gone: &[], now: clock::now() };
            let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
            println!("pressed: {:?}", mac.act(permit, clock::now() + LONGEST_CALL));
            nap(1500);
            let now = mac.read(permit_app, Scope::Whole, clock::now() + LONGEST_CALL);
            let now = now.map(|v| v.controls.into_iter().find(meant).map(|c| (c.role, c.tick, c.selected)));
            println!("on the page after it: {now:?}");
            break;
        }
    }
}
