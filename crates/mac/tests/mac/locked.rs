//! What an agent hears while the Mac is locked: that it is, and not that an app has no window. Nobody is asked about a step, and nothing is done.
//! It locks the screen for good, so it is the last thing that a hosted machine does.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[allow(dead_code)]
mod form;

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use serde_json::json;

const LOCKED: &str = "the Mac is locked, and nothing can be read or done until it is unlocked";

/// Says yes to everything, and counts what was asked about a step. Whether an agent may use an app at all is asked before anything is read, so
/// for now that still comes while the Mac is locked.
#[derive(Default)]
struct Yes(AtomicUsize);

impl Ask for Yes {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        self.0.fetch_add(usize::from(!question.what.starts_with("use “")), Ordering::SeqCst);
        Said::Once
    }
}

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it locks the screen. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this locks the screen: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let ok = std::panic::catch_unwind(all).is_ok();
        println!("{} a locked Mac is named as such", if ok { "ok    " } else { "FAILED" });
        std::process::exit(i32::from(!ok));
    });
    front::turn(main);
}

fn all() {
    let folder = std::env::temp_dir().join(format!("thirdhand-locked-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let form = form::open(&folder, 0);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let person = Yes::default();
    let call = |level| Call { caller: Caller::at(level), person: &person, cancelled: &|| false };
    let look = |app| engine.look(&call(Level::Full), Some(app), None, None);
    let press = || engine.act(&call(Level::Ask), "Contract", &json!([{"do": "click", "target": "Go"}]));

    // Unlocked: the form is read, its button is asked about and pressed, and the lock is no reason for anything.
    form::wait("the form can be read", || look("Contract").text.contains("\"Go\"").then_some(()));
    let out = press();
    assert!(!out.failed && person.0.load(Ordering::SeqCst) > 0, "unlocked: {}", out.text);
    form::wait("the button was pressed", || form.told().contains(&"Go".to_owned()).then_some(()));
    let out = look("Finder");
    println!("       Finder, unlocked: {}", out.text.lines().take(3).collect::<Vec<_>>().join(" / "));
    assert!(!out.text.contains(LOCKED), "it isn't locked: {}", out.text);

    let source = "import ctypes; ctypes.CDLL('/System/Library/PrivateFrameworks/login.framework/login').SACLockScreenImmediate()";
    assert!(Command::new("/usr/bin/python3").args(["-c", source]).status().unwrap().success());
    let from = clock::now();
    form::wait("the lock is named", || {
        let out = look("Contract");
        (out.failed && out.text.contains(LOCKED)).then_some(())
    });
    println!("       named {:.0?} after the call to lock", clock::now().since(from));
    std::thread::park_timeout(Duration::from_secs(3));

    let (asked, told) = (person.0.load(Ordering::SeqCst), form.told());
    for app in ["Contract", "Finder"] {
        let out = look(app);
        println!("       {app}, locked: {}", out.text);
        assert!(out.failed && out.text.contains(LOCKED), "{app}, locked: {}", out.text);
    }
    let out = press();
    println!("       a press, locked: {}", out.text);
    assert!(out.failed && out.text.contains(LOCKED), "a press, locked: {}", out.text);
    std::thread::park_timeout(Duration::from_secs(1));
    assert_eq!(person.0.load(Ordering::SeqCst), asked, "somebody was asked about a step while it was locked");
    assert_eq!(form.told(), told, "something was done while it was locked");
}
