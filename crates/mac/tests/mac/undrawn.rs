//! A page of Chrome's that nobody can see isn't told and not used, since it may be old, and the agent hears why. The page changes while it is
//! covered or minimised: a look then must not have the button as it was, and a step must not press it as it is by now.

use std::path::Path;
use std::process::Command;
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::Duration;

use engine::{Engine, Limits, Outcome};
use mac_hands::{Mac, clock};
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType};
use serde_json::json;

use super::form::bundle;
use super::{call, text};

/// It changes by itself 6 s after it has come, and again whenever its button is pressed.
const PAGE: &str = "<!doctype html><title>Shop</title><button id=b>Buy one</button><script>
setTimeout(() => b.textContent = 'Buy two', 6000);
b.onclick = () => document.title = 'Pressed';</script>";
const OLD: &str = "What is known of this page may be old: ";

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

/// The browser's own process: its others are told what they are for.
fn pid(profile: &str) -> i32 {
    let all = Command::new("ps").args(["-axo", "pid=,command="]).output().unwrap();
    let all = String::from_utf8_lossy(&all.stdout).into_owned();
    let its = all
        .lines()
        .find(|l| l.contains(profile) && !l.contains("--type=") && l.contains("MacOS/Google Chrome"));
    its.and_then(|l| l.split_whitespace().next()?.parse().ok()).expect("no such Chrome")
}

fn minimise(pid: i32) {
    // SAFETY: takes any number, and what is given back belongs to us. The place for it is ours.
    unsafe {
        let app = AXUIElement::new_application(pid);
        let mut out: *const CFType = std::ptr::null();
        let _ = app.copy_attribute_value(&CFString::from_static_str("AXWindows"), NonNull::from(&mut out));
        let all = CFRetained::from_raw(NonNull::new(out.cast_mut()).expect("it tells no windows"));
        let all = all.downcast::<CFArray>().unwrap();
        for n in 0..all.count() {
            let window = &*all.value_at_index(n).cast::<AXUIElement>();
            let _ =
                window.set_attribute_value(&CFString::from_static_str("AXMinimized"), CFBoolean::new(true));
        }
    }
}

pub(crate) fn isnt_told(folder: &Path) {
    let cover = folder.join("cover");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/cover.swift");
    let built = Command::new("swiftc").args(["-swift-version", "5", source, "-o"]).arg(&cover).status();
    assert!(built.unwrap().success());
    bundle(folder, &cover, "Cover");
    let (page, profile) = (folder.join("undrawn.html"), folder.join("undrawn"));
    std::fs::write(&page, PAGE).unwrap();
    let profile = format!("--user-data-dir={}", profile.display());
    let mut open = Command::new("open");
    open.args(["-a", "Google Chrome", "-n", "--args", "--no-first-run", "--no-default-browser-check"]);
    assert!(open.arg(&profile).arg(&page).status().unwrap().success());
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let look = || engine.look(&call(), Some("Google Chrome"), None, None);
    let waits = |has: &str| {
        let from = clock::now();
        while !look().text.contains(has) {
            assert!(
                clock::now().since(from) < Duration::from_secs(30),
                "never told {has}: {}",
                text(&look())
            );
            pause(100);
        }
    };
    waits("\"Buy one\"");

    let mut open = Command::new("open");
    open.arg(folder.join("Cover.app")).arg("--args").arg(folder.join("cover.pid"));
    assert!(open.status().unwrap().success());
    pause(9000);
    let hidden = |step: &Outcome, seen: &Outcome| {
        println!("{}{}", text(seen), text(step));
        assert!(!seen.text.contains("\"Buy "), "a page that isn't drawn was told");
        assert!(seen.text.contains("has no page that can be read: "), "the look doesn't say why");
        assert!(step.failed && step.text.contains(OLD), "the step doesn't say why");
    };
    let step =
        |target: &str| engine.act(&call(), "Google Chrome", &json!([{"do": "click", "target": target}]));
    let (tried, seen) = (step("Buy one"), look());
    assert!(tried.text.contains("`front`"), "the way on isn't named");
    hidden(&tried, &seen);
    assert!(Command::new("pkill").args(["-x", "Cover"]).status().unwrap().success());
    waits("\"Buy two\"");
    assert!(!look().text.contains("Pressed"), "the page was pressed while it was covered");
    assert!(!step("Buy two").failed);

    // Its one window is in the Dock now, and the way on takes it out.
    let own = pid(&profile);
    minimise(own);
    pause(2500);
    hidden(&step("Buy two"), &look());
    let front = engine.act(&call(), "Google Chrome", &json!([{"do": "front"}]));
    println!("{}", text(&front));
    waits("\"Buy two\"");
    let _ = Command::new("pkill").args(["-f", "--", &profile]).status();
}
