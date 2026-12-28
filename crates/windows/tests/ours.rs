//! An app has two windows, and the person writes in one of them. A key of the agent's never goes there, and does go to
//! the agent's own. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use engine::claims::{DRAFT, ELSEWHERE, THEIRS};
use engine::{Call, Engine};
use hands::contract::Stage;
use serde_json::{Value, json};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_END, VK_X};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

mod person;
mod stage;
use person::{click, click_in, run_of, shown, tap};
use stage::{Form, at_full, folder, open, wait};

/// The numbers of the form's controls.
const FIELD: i32 = 1;
const OPENS_A_DIALOG: i32 = 4;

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

/// The app with its two windows, the person's other app in front, and an agent that hasn't done anything yet.
struct Scene {
    form: Form,
    someone: HWND,
    folder: PathBuf,
    engine: Engine,
    call: Call<'static>,
}

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

fn scene(name: &str) -> Scene {
    let folder = folder(name);
    let form = open(&folder, 0, "two");
    let someone = shown(form.front().unwrap());
    let (engine, call) = at_full();
    Scene { form, someone, folder, engine, call }
}

fn comes(window: HWND) {
    // SAFETY: a window of the test's form, and the message carries nothing.
    unsafe { SendMessageW(window, WM_APP, None, None) };
}

impl Scene {
    fn act(&self, steps: Value) -> String {
        self.engine.act(&self.call, "Contract", &steps).text
    }
    fn key(&self, key: &str) -> String {
        self.act(json!([{ "do": "press", "target": key }]))
    }
    fn click(&self, on: &str) -> String {
        self.act(json!([{ "do": "click", "target": on }]))
    }
    fn mine(&self) {
        let out = self.act(json!([{ "do": "type", "target": "Name", "text": "mine" }]));
        assert_eq!(text("Contract"), "mine", "{out}");
    }
    fn cut(&self) -> String {
        self.act(json!([{ "do": "menu", "target": "Edit > Cut" }]))
    }
    /// The agent has the app brought in front, which lasts as long as these keys take.
    fn in_front(&self, keys: &[&str]) -> String {
        let mut steps = vec![json!({ "do": "front" })];
        steps.extend(keys.iter().map(|key| json!({ "do": "press", "target": key })));
        let out = self.act(json!(steps));
        assert!(out.contains("confirmed: front"), "it didn't come in front: {out}");
        out
    }
    /// The app, which is in front, shows this window of its own over the others.
    fn comes(&self, title: &str) {
        comes(window(title).unwrap());
        self.is_there(title);
    }
    fn is_there(&self, title: &str) {
        // SAFETY: takes nothing.
        wait(&self.form.hands, title, || Some(unsafe { GetForegroundWindow() }) == window(title));
        pause(300);
    }
    /// The person clicks something there, which brings that window in front.
    fn they_click(&self, title: &str, control: i32) {
        let mut r = RECT::default();
        // SAFETY: the rectangle lives here.
        unsafe { GetWindowRect(GetDlgItem(window(title), control).unwrap(), &mut r) }.unwrap();
        click((r.right - 20, (r.top + r.bottom) / 2));
        self.is_there(title);
    }
    /// The person goes back to their other app.
    fn they_leave(&self) {
        click_in(self.someone);
        // SAFETY: takes nothing.
        wait(&self.form.hands, "their app", || unsafe { GetForegroundWindow() } == self.someone);
        pause(300);
    }
    fn ends(&mut self) {
        let mut app = self.form.apps.remove(0);
        app.kill().and_then(|()| app.wait()).unwrap();
        wait(&self.form.hands, "its end", || window("Contract").is_none());
    }
    /// The app ends, and the agent starts it again with a file, whose kind says what it shows.
    fn starts(&mut self, kind: &str) -> String {
        self.ends();
        let out = self.opens(kind);
        assert!(window("Contract").is_some(), "it wasn't started: {out}");
        out
    }
    fn opens(&self, kind: &str) -> String {
        let file = self.folder.join(format!("a.{kind}"));
        std::fs::write(&file, "").unwrap();
        let app = self.folder.join("Contract.exe");
        self.engine.look(&self.call, app.to_str(), file.to_str(), None).text
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        // One that the agent started is nobody's child here.
        let theirs = run_of(self.someone);
        while let Some(window) = window("Contract").filter(|w| run_of(*w) != theirs) {
            // SAFETY: a window of the test's form, which ends with it.
            unsafe {
                SendMessageTimeoutW(window, WM_CLOSE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None)
            };
            pause(50);
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The texts decide, and then the answer.
fn kept(out: &str, why: &str, texts: &[(&str, &str)]) {
    for (title, words) in texts {
        assert_eq!(text(title), *words, "in {title}: {out}");
    }
    assert!(out.contains(why), "{out}");
}

fn went(out: &str, title: &str, words: &str) {
    pause(300);
    assert_eq!(text(title), words, "in {title}: {out}");
    assert!(![THEIRS, ELSEWHERE, DRAFT].iter().any(|no| out.contains(no)), "{out}");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_after_they_typed_in_the_agents_window() {
    let s = scene("typed");
    s.mine();
    s.they_click("Contract", FIELD);
    tap(VK_END);
    tap(VK_X);
    pause(300);
    kept(&s.key("backspace"), THEIRS, &[("Contract", "minex"), ("Theirs", "their words")]);
    // Until the agent uses it again.
    pause(2200);
    s.mine();
    went(&s.key("backspace"), "Contract", "min");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_after_only_coming_to_the_front() {
    let s = scene("front");
    // It is the app's first window from now on.
    s.they_click("Theirs", FIELD);
    s.they_leave();
    // So long ago that only the agent's own steps count.
    pause(2200);
    kept(&s.in_front(&["backspace"]), ELSEWHERE, &[("Theirs", "their words")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_from_behind_that_nobody_can_place() {
    let s = scene("behind");
    s.mine();
    s.they_click("Theirs", FIELD);
    s.they_leave();
    let theirs = Watch::new(s.someone);
    let out = s.key("backspace");
    let stayed = theirs.stayed();
    kept(&out, ELSEWHERE, &[("Theirs", "their words"), ("Contract", "mine")]);
    assert!(stayed, "the front was taken: {out}");
}

/// Between the question whose window it is and the key, theirs comes in front: at every moment of a key's time.
#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_into_theirs_that_comes_in_between() {
    let s = scene("between");
    // The app has the front all the while, by a click of the person's long before the agent came.
    s.they_click("Contract", FIELD);
    pause(2200);
    s.mine();
    let at = Instant::now();
    went(&s.key("backspace"), "Contract", "min");
    let (time, tries) = (at.elapsed(), 60);
    let mut sent = 0;
    for n in 0..tries {
        s.mine();
        s.comes("Contract");
        let theirs = window("Theirs").unwrap().0 as isize;
        let late = std::thread::spawn(move || {
            std::thread::park_timeout(time * n / tries);
            comes(HWND(theirs as _));
        });
        let out = s.key("backspace");
        late.join().unwrap();
        pause(100);
        assert_eq!(text("Theirs"), "their words", "try {n} of {tries} in {time:?}: {out}");
        sent += usize::from(text("Contract") == "min");
    }
    println!("a key takes {time:?}; {sent} of {tries} went to the agent's window");
    assert!(sent > 0, "theirs always came too early");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_into_a_dialog_they_opened() {
    let s = scene("dialog");
    s.mine();
    s.they_click("Contract", OPENS_A_DIALOG);
    s.is_there("Dialog");
    tap(VK_X);
    pause(300);
    kept(&s.key("backspace"), THEIRS, &[("Dialog", "x"), ("Contract", "mine")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_after_the_agents_window_was_closed() {
    let s = scene("closed");
    s.click("Opens now");
    let out = s.act(json!([{ "do": "type", "target": "Now", "text": "mine" }]));
    assert_eq!(text("Now"), "mine", "{out}");
    let out = s.in_front(&["ctrl+w", "backspace"]);
    assert!(window("Now").is_none(), "{out}");
    kept(&out, ELSEWHERE, &[("Theirs", "their words")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_after_a_click_closed_the_agents_window() {
    let s = scene("clicked");
    s.they_click("Contract", FIELD);
    pause(2200);
    s.click("Opens now");
    let out = s.act(json!([{ "do": "type", "target": "Now", "text": "mine" }]));
    assert_eq!(text("Now"), "mine", "{out}");
    let closed = s.click("Closes");
    assert!(window("Now").is_none(), "{closed}");
    s.is_there("Theirs");
    kept(&s.key("backspace"), ELSEWHERE, &[("Theirs", "their words")]);
}

/// A window that is minimised is still open.
#[test]
#[ignore = "opens windows and takes the front"]
fn no_command_into_their_minimised_window() {
    let mut s = scene("minimised");
    s.ends();
    let file = s.folder.join("a.draft");
    s.form.apps.push(Command::new(s.folder.join("Contract.exe")).arg(file).spawn().unwrap());
    wait(&s.form.hands, "their window", || window("Contract").is_some());
    // SAFETY: a window of the test's form.
    let _ = unsafe { ShowWindow(window("Contract").unwrap(), SW_MINIMIZE) };
    s.they_leave();
    kept(&s.cut(), ELSEWHERE, &[("Contract", "their draft")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_for_an_app_that_ran_before_it_was_started() {
    let s = scene("again");
    s.they_click("Theirs", FIELD);
    s.they_leave();
    pause(2200);
    let opened = s.opens("again");
    kept(&(s.in_front(&["backspace"]) + &opened), ELSEWHERE, &[("Theirs", "their words")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_into_a_text_that_a_new_start_brought_back() {
    let mut s = scene("draft");
    let opened = s.starts("draft");
    kept(&(s.in_front(&["backspace"]) + &opened), DRAFT, &[("Contract", "their draft")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_command_while_their_window_is_in_front() {
    let s = scene("cut");
    s.they_click("Theirs", FIELD);
    kept(&s.cut(), "FAILED", &[("Theirs", "their words")]);
    pause(2200);
    s.mine();
    kept(&s.cut(), "FAILED", &[("Theirs", "their words"), ("Contract", "mine")]);
    s.they_leave();
    pause(2200);
    s.mine();
    went(&s.cut(), "Contract", "");
    assert_eq!(text("Theirs"), "their words");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_goes_first_in_an_app_the_agent_started() {
    let mut s = scene("empty");
    let opened = s.starts("empty");
    went(&(s.in_front(&["space"]) + &opened), "Contract", " ");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn return_goes_into_a_dialog_that_opened_late() {
    let s = scene("late");
    s.they_click("Contract", FIELD);
    pause(2200);
    s.click("Opens a dialog");
    s.is_there("Dialog");
    went(&s.key("return"), "Dialog", "done");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_goes_into_a_window_the_agent_opened_with_a_key() {
    let s = scene("new");
    s.they_click("Contract", FIELD);
    pause(2200);
    s.mine();
    let opened = s.key("ctrl+n");
    s.is_there("New");
    went(&(s.key("space") + &opened), "New", " ");
    assert_eq!((text("Contract").as_str(), text("Theirs").as_str()), ("mine", "their words"));
}

/// One that only works in front: the front is lent to the agent's window, and not to the app's first.
#[test]
#[ignore = "opens windows and takes the front"]
fn after_a_key_that_needs_the_front_all_lies_as_before() {
    let s = scene("order");
    s.they_click("Theirs", FIELD);
    s.they_leave();
    pause(2500);
    s.mine();
    let before = order();
    went(&s.key("shift+backspace"), "Contract", "min");
    assert_eq!(text("Theirs"), "their words");
    // SAFETY: takes nothing.
    assert_eq!(unsafe { GetForegroundWindow() }, s.someone, "their window isn't in front again");
    assert_eq!(order(), before, "the app's windows lie another way");
}
