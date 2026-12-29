//! A Chrome whose page is gone for good, as after a crash of what draws it: however long ago that was, no look passes the
//! rest of the window off as all there is.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use engine::{Engine, Limits};
use mac_hands::{Mac, clock};

use super::{call, text};

const MISSING: &str = "A window of this app has no page that can be read";
/// Longer than a page is waited for (10 s), so that what is said afterwards is seen too.
const WATCHED: Duration = Duration::from_secs(20);

fn pause() {
    std::thread::park_timeout(Duration::from_millis(200));
}

pub(crate) fn for_good(folder: &Path) {
    let page = folder.join("missing.html");
    std::fs::write(&page, "<!doctype html><title>Shop</title><button>Buy</button>").unwrap();
    let profile = format!("--user-data-dir={}", folder.join("missing").display());
    let mut open = Command::new("open");
    open.args(["-g", "-a", "Google Chrome", "-n", "--args", "--no-first-run", "--no-default-browser-check"]);
    assert!(open.arg(&profile).arg(&page).status().unwrap().success());
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let look = || engine.look(&call(), Some("Google Chrome"), None, None);
    let from = clock::now();
    while !look().text.contains("\"Buy\"") {
        assert!(clock::now().since(from) < Duration::from_secs(30), "the page never came");
        pause();
    }
    assert!(!look().text.contains(MISSING), "the page is there");

    // The processes that draw pages, of this Chrome alone.
    let drawing = format!("type=renderer.*{profile}|{profile}.*type=renderer");
    assert!(Command::new("pkill").args(["-9", "-f", "--", &drawing]).status().unwrap().success());
    let (from, mut last, mut bare, mut end) = (clock::now(), "", Vec::new(), String::new());
    while clock::now().since(from) < WATCHED {
        let seen = look();
        let after = clock::now().since(from);
        let now = match &seen.text {
            _ if seen.failed => "no answer",
            t if t.contains("\"Buy\"") => "the page",
            t if t.contains(MISSING) => "missing",
            t if t.contains("still loading") => "loading",
            _ => "nothing said",
        };
        if now != last {
            println!("       after {after:?}: {now}");
            last = now;
        }
        if now == "nothing said" {
            bare.push(after);
        }
        end = text(&seen);
        pause();
    }
    let _ = Command::new("pkill").args(["-f", "--", &profile]).status();
    assert!(bare.is_empty(), "passed off as all there is, {} times from {:?}:\n{end}", bare.len(), bare[0]);
    assert_eq!(last, "missing", "{end}");
}
