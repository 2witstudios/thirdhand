//! For a trial only: what apps answer when asked what has the cursor, from behind and in front, by the raw answer of macOS. Each line
//! begins with CURSOR. -25212 is "no value", -25205 "no such attribute". No text of anything is written down.

use std::ptr::NonNull;

use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFRetained, CFString, CFType};

use super::*;

#[path = "lands.rs"]
mod lands;

/// What macOS says to this, and the thing itself.
fn raw(el: &AXUIElement, name: &'static str) -> (i32, Option<CFRetained<CFType>>) {
    let mut got: *const CFType = std::ptr::null();
    // SAFETY: a name, and a place of ours to write to. What it gives is ours to let go of.
    unsafe {
        let said = el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut got));
        (said.0, NonNull::new(got.cast_mut()).map(|got| CFRetained::from_raw(got)))
    }
}

/// What has the cursor, by its sort, and whether that is the window in use.
fn cursor(of: &AXUIElement) -> String {
    let (said, el) = raw(of, "AXFocusedUIElement");
    let (_, window) = raw(of, "AXFocusedWindow");
    let sort = |el: &AXUIElement| {
        ["AXRole", "AXSubrole"]
            .map(|n| placed::ask(el, n).map(|v| dialogs::text(&v)).unwrap_or_default())
            .join("/")
    };
    let window = window.as_deref().and_then(|w| w.downcast_ref::<AXUIElement>());
    let what = match el.as_deref().and_then(|el| el.downcast_ref::<AXUIElement>()) {
        Some(el) if Some(el) == window => format!("THE WINDOW ITSELF {}", sort(el)),
        Some(el) => sort(el),
        None => "nothing given".to_owned(),
    };
    format!("{said} {what}, window in use {}", window.map_or("none".to_owned(), sort))
}

/// Asks from behind, and then again and again once it is in front.
fn asked(what: &str, run: u32, other: u64) {
    // SAFETY: a number.
    let app = unsafe { AXUIElement::new_application(run as i32) };
    assert!(mac_hands::quirks::bring_without_windows(other));
    form::wait("the other app in front", || (front::now().app == Some(other)).then_some(()));
    pause(1000);
    println!("CURSOR {what}, from behind: {}", cursor(&app));
    assert!(mac_hands::quirks::bring_without_windows(run.into()));
    let from = clock::now();
    let mut last = String::new();
    while clock::now().since(from) < Duration::from_millis(1500) {
        let now = format!("in front {}: {}", front::now().app == Some(run.into()), cursor(&app));
        if now != last {
            println!("CURSOR {what}, {:.0?} after it was brought, {now}", clock::now().since(from));
            last = now;
        }
        pause(5);
    }
}

/// Apps that draw their fields themselves, with the cursor in a password field, in a text field, and with nothing chosen.
fn drawn(folder: &std::path::Path, other: u64) {
    let sources = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/cursors/");
    for (kind, with, source) in [("Swing", "java", "Swing.java"), ("Tk", "/usr/bin/wish", "tk.tcl")] {
        for has in ["password", "text", "nothing"] {
            let pid = folder.join(format!("{kind}-{has}.pid"));
            let started = Command::new(with).arg(format!("{sources}{source}")).arg(has).arg(&pid).spawn();
            let Ok(mut app) = started else {
                println!("CURSOR {kind}: not on this Mac");
                break;
            };
            let done = std::panic::catch_unwind(|| {
                let run = form::wait(kind, || std::fs::read_to_string(&pid).ok()?.parse().ok());
                pause(2000);
                (0..5).for_each(|_| asked(&format!("{kind}, the cursor in {has}"), run, other));
            });
            println!("CURSOR {kind}, {has}: asked {}", done.is_ok());
            let _ = app.kill();
            let _ = app.wait();
        }
    }
}

pub(crate) fn told(port: u16) -> usize {
    let folder = std::env::temp_dir().join(format!("thirdhand-cursors-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build_one(&folder, "cursors/main.swift", &["Cursors", "Beside", "Secret"]);
    let start = |name: &str| -> u32 {
        let book = folder.join(format!("{name}.txt"));
        let app = folder.join(format!("{name}.app"));
        assert!(Command::new("open").arg(app).arg("--args").arg(&book).status().unwrap().success());
        let pid = folder.join(format!("{name}.txt.pid"));
        form::wait(name, || std::fs::read_to_string(&pid).ok()?.parse().ok())
    };
    let (run, other) = (start("Cursors"), u64::from(start("Beside")));
    pause(1500);
    let secret = start("Secret");
    pause(1500);
    (0..20).for_each(|_| asked("ours: asks for a password as it comes", secret, other));
    let states =
        ["the window", "drawn, tells nothing", "drawn, takes text", "text field", "button", "SwiftUI"];
    for state in states {
        // With the cursor in a field: whether it ever names the window first is what counts, so more than once.
        for _ in 0..if state == "text field" { 20 } else { 1 } {
            asked(&format!("ours: {state}"), run, other);
        }
        // What a letter does there.
        let book = folder.join("Cursors.txt");
        let lines = || std::fs::read_to_string(&book).unwrap_or_default();
        let had = lines().lines().count();
        key(0, CGEventFlags::empty());
        pause(300);
        println!("CURSOR ours: {state}, a letter: {:?}", lines().lines().skip(had).collect::<Vec<_>>());
        assert!(Command::new("kill").args(["-USR1", &run.to_string()]).status().unwrap().success());
        pause(500);
        println!("CURSOR {:?}", lines().lines().last());
    }
    lands::measured(port, other);
    drawn(&folder, other);
    let page = format!("http://127.0.0.1:{port}/plain");
    // Its field has the cursor from the start.
    let field = format!("http://127.0.0.1:{port}/theirs");
    let note = folder.join("note.txt");
    std::fs::write(&note, "Words").unwrap();
    let note = note.to_str().unwrap();
    // Each as it is once it has started, with nothing clicked.
    let apps: [(&str, &[&str]); 16] = [
        ("Finder", &["/Applications"]),
        ("Mail", &["-a", "Mail"]),
        ("Safari", &["-a", "Safari"]),
        ("Safari", &["-a", "Safari", &page]),
        ("Google Chrome", &["-a", "Google Chrome", "--args", "--no-first-run", "--no-default-browser-check"]),
        ("Google Chrome", &["-a", "Google Chrome", &page]),
        ("Safari", &["-a", "Safari", &field]),
        ("Google Chrome", &["-a", "Google Chrome", &field]),
        ("Calculator", &["-a", "Calculator"]),
        ("TextEdit", &["-a", "TextEdit", note]),
        ("Preview", &["-a", "Preview"]),
        ("Notes", &["-a", "Notes"]),
        ("Calendar", &["-a", "Calendar"]),
        ("System Settings", &["-a", "System Settings"]),
        ("Terminal", &["-a", "Terminal"]),
        ("Maps", &["-a", "Maps"]),
    ];
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    for (n, (name, how)) in apps.into_iter().enumerate() {
        if !Command::new("open").args(how).status().unwrap().success() {
            println!("CURSOR {name}: not on this Mac");
            continue;
        }
        pause(6000);
        // As the hands do: a browser tells of its pages only once it is asked for them.
        let look = engine.look(&call(), Some(name), None, None);
        pause(1000);
        let out = Command::new("pgrep").args(["-x", name]).output().unwrap();
        let first = String::from_utf8_lossy(&out.stdout).lines().next().and_then(|l| l.parse().ok());
        let Some(run) = first else {
            println!("CURSOR {name}: it doesn't run");
            continue;
        };
        println!("CURSOR {name} {n}, {:?}: our look failed {}", how.first(), look.failed);
        let done = std::panic::catch_unwind(|| {
            let times = if name == "TextEdit" || how.contains(&field.as_str()) { 20 } else { 1 };
            (0..times).for_each(|_| asked(&format!("{name} {n}"), run, other));
        });
        println!("CURSOR {name} {n}: asked {}", done.is_ok());
        if name == "Finder" {
            // The same without a window: only the desktop is there.
            key(13, CGEventFlags::MaskCommand);
            pause(1000);
            let _ = std::panic::catch_unwind(|| asked("Finder without a window", run, other));
        }
    }
    for name in [
        "Mail",
        "Safari",
        "Google Chrome",
        "Calculator",
        "TextEdit",
        "Preview",
        "Notes",
        "Calendar",
        "System Settings",
        "Terminal",
        "Maps",
        "Cursors",
        "Beside",
        "Secret",
    ] {
        let _ = Command::new("pkill").args(["-x", name]).status();
    }
    let _ = std::fs::remove_dir_all(&folder);
    0
}
