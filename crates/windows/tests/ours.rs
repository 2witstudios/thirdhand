//! An app has two windows, and the person writes in one of them. A key of the agent's never goes there, and does go to
//! the agent's own. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread::JoinHandle;
use std::time::Duration;

use hands::contract::Stage;
use serde_json::{Value, json};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

mod person;
mod stage;
use person::{click, shown, switch_to};
use stage::{at_full, folder, open, wait};

fn window(title: &str) -> Option<HWND> {
    // SAFETY: the names outlive the call.
    unsafe { FindWindowW(w!("ContractForm"), &HSTRING::from(title)) }.ok()
}

fn field(title: &str) -> HWND {
    // SAFETY: takes a handle and a number.
    unsafe { GetDlgItem(window(title), 1) }.unwrap()
}

fn text(title: &str) -> String {
    let mut words = [0u16; 100];
    let (most, to) = (Some(WPARAM(words.len())), Some(LPARAM(words.as_mut_ptr() as isize)));
    // SAFETY: Windows itself carries this message's text from another program, and the buffer is passed with its length.
    let n = unsafe { SendMessageW(field(title), WM_GETTEXT, most, to) }.0;
    String::from_utf16_lossy(&words[..n as usize])
}

/// The form's windows, the first on top.
fn order() -> Vec<isize> {
    let (mut found, mut last) = (Vec::new(), None);
    // SAFETY: the names outlive the call.
    while let Ok(next) = unsafe { FindWindowExW(None, last, w!("ContractForm"), None) } {
        found.push(next.0 as isize);
        last = Some(next);
    }
    found
}

/// Whether a window is in front all the while.
struct Watch(Arc<AtomicBool>, JoinHandle<bool>);

impl Watch {
    fn new(window: HWND) -> Watch {
        let (on, window) = (Arc::new(AtomicBool::new(true)), window.0 as isize);
        let watched = Arc::clone(&on);
        let eyes = std::thread::spawn(move || {
            let mut stayed = true;
            while watched.load(SeqCst) {
                // SAFETY: takes nothing.
                stayed &= unsafe { GetForegroundWindow() }.0 as isize == window;
                std::thread::park_timeout(Duration::from_millis(1));
            }
            stayed
        });
        Watch(on, eyes)
    }

    fn stayed(self) -> bool {
        self.0.store(false, SeqCst);
        self.1.join().unwrap()
    }
}

#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_goes_only_to_a_window_of_the_agents() {
    let folder = folder("ours");
    let form = open(&folder, 0, "two");
    let someone = shown(form.front().unwrap());
    let (engine, call) = at_full();
    let act = |steps: Value| engine.act(&call, "Contract", &steps).text;
    let key = || act(json!([{ "do": "press", "target": "backspace" }]));
    let after = |field: &str, key: &str| {
        act(json!([{ "do": "click", "target": field }, { "do": "press", "target": key }]))
    };
    let cut = || act(json!([{ "do": "menu", "target": "Edit > Cut" }]));
    let pause = |ms| std::thread::park_timeout(Duration::from_millis(ms));
    let mut wrong = Vec::new();
    let mut check = |what: &str, good: bool, saw: String| {
        println!(
            "{}  {what}{}",
            if good { "ok  " } else { "FAIL" },
            if good { String::new() } else { format!(": {saw}") }
        );
        if !good {
            wrong.push(format!("{what}\n{saw}"));
        }
    };
    // The person clicks into the text of this window.
    let goes_to = |title: &str| {
        switch_to(window(title).unwrap());
        let mut r = RECT::default();
        // SAFETY: the rectangle lives here.
        unsafe { GetWindowRect(field(title), &mut r) }.unwrap();
        click((r.right - 20, (r.top + r.bottom) / 2));
        // SAFETY: takes nothing.
        wait(&form.hands, title, || Some(unsafe { GetForegroundWindow() }) == window(title));
        pause(300);
    };
    let writes = || goes_to("Theirs");
    let sent = |out: &str| !out.contains("no key was sent: the app's cursor isn't known to be in the window");

    let out = key();
    check("nothing used yet, behind: no key", !sent(&out) && text("Theirs") == "their words", out);
    writes();
    let out = key();
    check("nothing used yet, they write: no key", !sent(&out) && text("Theirs") == "their words", out);
    let out = cut();
    check("nothing used yet, they write: no Cut", !sent(&out) && text("Theirs") == "their words", out);
    let typed = act(json!([{ "do": "type", "target": "Name", "text": "mine" }]));
    writes();
    let out = key();
    let good = !sent(&out) && text("Theirs") == "their words" && text("Contract") == "mine";
    check("the agent has a window, they write in theirs: no key", good, format!("{typed}\n{out}"));
    let out = cut();
    let good = !sent(&out) && text("Theirs") == "their words" && text("Contract") == "mine";
    check("the agent has a window, they write in theirs: no Cut", good, out);
    switch_to(someone);
    pause(300);
    // Where the cursor is, such an app doesn't say from behind. The front isn't taken to find that out.
    let theirs = Watch::new(someone);
    let out = key();
    let good = !sent(&out) && text("Theirs") == "their words" && text("Contract") == "mine";
    check("they are in another app, and nothing says where the cursor is: no key", good, out);
    check("and their app was in front all the while", theirs.stayed(), String::new());
    let out = after("Name", "backspace");
    let good = sent(&out) && text("Theirs") == "their words" && text("Contract") == "min";
    check(
        "they are in another app: the agent's window gets it",
        good,
        format!("{out}\n{}", text("Contract")),
    );

    // One that only works in front: the front is lent to the agent's window, and not to the app's first.
    let before = order();
    pause(1500);
    let out = after("Name", "shift+backspace");
    pause(500);
    let good = sent(&out) && text("Theirs") == "their words" && text("Contract") == "mi";
    check(
        "a key that needs the front goes to the agent's window",
        good,
        format!("{out}\n{}", text("Contract")),
    );
    // SAFETY: takes nothing.
    let front = unsafe { GetForegroundWindow() };
    check("their window is in front again after that", front == someone, format!("{front:?} {someone:?}"));
    check("and the app's windows lie as before", order() == before, format!("{before:?} {:?}", order()));
    let out = cut();
    let good = sent(&out) && text("Theirs") == "their words" && text("Contract").is_empty();
    check(
        "they are in another app: Cut works on the agent's window",
        good,
        format!("{out}\n{}", text("Contract")),
    );

    for (button, title, whose) in
        [("Opens now", "Now", true), ("Opens a dialog", "Dialog", true), ("Opens later", "Later", false)]
    {
        let clicked = act(json!([{ "do": "click", "target": button }]));
        wait(&form.hands, title, || window(title).is_some());
        goes_to(title);
        let out = key();
        let words = if whose { "new word" } else { "new words" };
        let good = sent(&out) == whose && text(title) == words && text("Theirs") == "their words";
        check(
            &format!("{button}: a key there is right: {whose}"),
            good,
            format!("{clicked}\n{out}\n{}", text(title)),
        );
        // SAFETY: a window of the test's form.
        let _ = unsafe { SendMessageW(window(title).unwrap(), WM_CLOSE, None, None) };
        switch_to(someone);
        pause(300);
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
