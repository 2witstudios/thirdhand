//! "Edit > Select All" ten times from behind someone else's app: how often it was done, how long the front was lent for it, and what
//! took the time meanwhile. A trial that compares two versions, so nothing here is red.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#[allow(dead_code)]
mod form;
#[allow(dead_code)]
mod photos;
mod timed;

use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::rules::{Caller, What, Where, Whose};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, front, helper};
use objc2::MainThreadMarker;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation};
use photos::{Person, allows};
use serde_json::json;

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let apps = std::env::temp_dir().join(format!("thirdhand-item-{}", std::process::id()));
        std::fs::create_dir_all(&apps).unwrap();
        form::build(&apps);
        for (n, browser) in ["Google Chrome"].into_iter().enumerate() {
            tries(browser, &apps, n);
        }
        println!("ok    it ran");
        std::process::exit(0);
    });
    front::turn(main);
}

fn tries(browser: &'static str, apps: &Path, n: usize) {
    let (got, wants) = (Arc::<Mutex<Vec<String>>>::default(), photos::Wants::default());
    *wants.lock().unwrap() = "menu";
    let address = format!("http://127.0.0.1:{}/", photos::serve(&got, &wants));
    let mut open = Command::new("open");
    open.args(["-g", "-a", browser]);
    if browser == "Safari" {
        open.arg(&address);
    } else {
        open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check"]);
        open.arg(format!("--user-data-dir={}", apps.join("profile").display())).arg(&address);
    }
    assert!(open.status().unwrap().success());
    let _form = form::open(apps, n);
    let someone = apps.join("Someone.app");
    let theirs = || {
        let _ = Command::new("open").arg(&someone).status();
        std::thread::park_timeout(Duration::from_secs(2));
    };
    let kept = vec![
        allows("apps", None, Where::AnyApp),
        allows("sites", None, Where::AnySite),
        allows("unclear", Some(What::Unclear), Where::AnySite),
    ];
    let agent = Some(Whose::Agent("tests".into(), "one".into()));
    let caller = Caller { kept, agent, ..Caller::default() };
    let engine = Engine::new(Arc::new(timed::Timed(Arc::new(Mac::default()))), Limits::default());
    let person = Person { yes: AtomicBool::new(true), asked: Mutex::default() };
    std::thread::park_timeout(Duration::from_secs(8));
    let all: &[(&str, &'static str)] = if browser == "Safari" {
        &[("one window", "menu")]
    } else {
        &[("one window", "menu"), ("one window, busy", "busy"), ("two windows", "menu")]
    };
    for (windows, mode) in all {
        *wants.lock().unwrap() = mode;
        if *windows == "two windows" {
            let _ = Command::new("open").args(["-a", browser]).status();
            std::thread::park_timeout(Duration::from_secs(1));
            // Command-N, and the page's window over the new one again.
            press(45, CGEventFlags::MaskCommand);
            std::thread::park_timeout(Duration::from_secs(2));
            press(50, CGEventFlags::MaskCommand);
            std::thread::park_timeout(Duration::from_secs(1));
        }
        theirs();
        // A page that has only just come in sight counts after 3 s.
        std::thread::park_timeout(Duration::from_secs(4));
        let (mut done, mut had) = (0, 0);
        for _ in 0..10 {
            got.lock().unwrap().clear();
            timed::told();
            let call = Call { caller: caller.clone(), person: &person, cancelled: &|| false };
            let step = json!([{"do": "menu", "target": "Edit > Select All"}]);
            let out = engine.act(&call, browser, &step);
            let lent: Vec<_> = out.borrowed.iter().map(|b| b.took).collect();
            println!(
                "       TRY {browser}, {windows}: failed {}, lent for {lent:.0?}, in front: {:?}",
                out.failed,
                timed::told()
            );
            println!("       {:?}", out.receipts);
            // Then nothing that follows says anything, and a hosted Mac is waited for by others.
            if out.text.contains("busy at the computer") {
                println!("FAILED: a key is held");
                std::process::exit(1);
            }
            std::thread::park_timeout(Duration::from_secs(1));
            done += usize::from(!out.failed);
            had += usize::from(!got.lock().unwrap().is_empty());
        }
        println!(
            "       SUM {browser}, {windows}: {done} of 10 said to be done, and the page had it {had} times"
        );
    }
}

/// A key of the person's, as from the hardware.
fn press(key: u16, held: CGEventFlags) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    // Command goes down before it and up after it: else macOS takes it as held from then on, and no step gets the front.
    let none = CGEventFlags::empty();
    for (key, down, flags) in [(55, true, held), (key, true, held), (key, false, held), (55, false, none)] {
        let key = CGEvent::new_keyboard_event(source.as_deref(), key, down);
        CGEvent::set_flags(key.as_deref(), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, key.as_deref());
    }
}
