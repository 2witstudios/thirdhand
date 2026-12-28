//! After the front was lent every window lies where it lay: the person has more than one, and what covers one of them
//! would stay there until they click it. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use hands::contract::Stage as _;
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

mod person;
mod stage;
use person::{click_in, shown};
use stage::{at_full, folder, open, wait};

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

/// The tests' windows, the topmost first.
fn order() -> Vec<isize> {
    let (mut found, mut last) = (Vec::new(), None);
    // SAFETY: the names outlive the call.
    while let Ok(next) = unsafe { FindWindowExW(None, last, w!("ContractForm"), None) } {
        found.push(next.0 as isize);
        last = Some(next);
    }
    found
}

/// The person works in the first window. So many of theirs lie `over` the app's and `under` it, and `lends` says whether the steps
/// can't be done from behind.
fn all_lies_as_before(name: &str, over: usize, under: usize, steps: &Value, lends: bool) {
    let folder = folder(name);
    let mut form = open(&folder, 0, "");
    let app = shown(form.apps[0].id().into());
    let mut theirs = vec![shown(form.front().unwrap())];
    for n in 1..over + under {
        let to = folder.join(format!("Other{n}.exe"));
        std::fs::copy(env!("CARGO_BIN_EXE_contract-form"), &to).unwrap();
        let other = Command::new(to).arg(folder.join(format!("{n}.txt"))).arg("front").spawn().unwrap();
        let run = u64::from(other.id());
        form.apps.push(other);
        wait(&form.hands, "another window of theirs", || person::if_shown(run).is_some());
        theirs.push(shown(run));
    }
    // Each asks for the front once more by itself.
    pause(1000);
    let first = theirs[0];
    let mut lie = theirs;
    lie.insert(over, app);
    for two in lie.windows(2) {
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // SAFETY: windows of the tests' forms.
        unsafe { SetWindowPos(two[1], Some(two[0]), 0, 0, 0, 0, how) }.unwrap();
    }
    click_in(first);
    // SAFETY: takes nothing.
    wait(&form.hands, "their window", || unsafe { GetForegroundWindow() } == first);
    let lie: Vec<isize> = lie.iter().map(|w| w.0 as isize).collect();
    assert_eq!(order(), lie, "the test didn't get them to lie so");
    let (on, came, ours) =
        (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)), app.0 as isize);
    let (goes_on, it_came) = (Arc::clone(&on), Arc::clone(&came));
    let eyes = std::thread::spawn(move || {
        while goes_on.load(SeqCst) {
            // SAFETY: takes nothing.
            if unsafe { GetForegroundWindow() }.0 as isize == ours {
                it_came.store(true, SeqCst);
            }
            std::thread::park_timeout(Duration::from_millis(1));
        }
    });
    let (engine, call) = at_full();
    let out = engine.act(&call, "Contract", steps).text;
    pause(1000);
    on.store(false, SeqCst);
    eyes.join().unwrap();
    assert!(!out.contains("FAILED"), "{out}");
    assert!(came.load(SeqCst) || !lends, "the front wasn't lent: {out}");
    // SAFETY: takes nothing.
    assert_eq!(unsafe { GetForegroundWindow() }, first, "their window isn't in front: {out}");
    assert_eq!(order(), lie, "the windows lie another way ({ours} is the app's): {out}");
}

/// Beside another window of theirs that the app isn't over, and between two others.
fn both(name: &str, steps: &Value, lends: bool) {
    all_lies_as_before(&format!("{name}-two"), 2, 0, steps, lends);
    all_lies_as_before(&format!("{name}-three"), 2, 1, steps, lends);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn after_a_command_that_only_works_in_front() {
    let steps =
        json!([{ "do": "type", "target": "Name", "text": "mine" }, { "do": "press", "target": "ctrl+s" }]);
    both("save", &steps, true);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn after_the_app_was_brought_in_front() {
    let steps = json!([{ "do": "front" }, { "do": "press", "target": "ctrl+s" }]);
    both("front", &json!([{ "do": "type", "target": "Name", "text": "mine" }, steps[0], steps[1]]), true);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn after_a_list() {
    both("list", &json!([{ "do": "choose", "target": "Plan", "text": "Team" }]), false);
}
