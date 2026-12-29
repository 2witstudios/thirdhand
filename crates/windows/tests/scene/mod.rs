//! An app with two windows, one the agent's and one the person's, and what both do there.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread::JoinHandle;
use std::time::Duration;

use engine::claims::{DRAFT, ELSEWHERE, THEIRS};
use engine::{Call, Engine};
use hands::contract::Stage;
use serde_json::{Value, json};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

use crate::person::{click, click_in, run_of, shown};
use crate::stage::{Form, at_full, open, wait};

/// The numbers of the form's controls.
pub(crate) const WORD: i32 = 0;
pub(crate) const FIELD: i32 = 1;
pub(crate) const OPENS_A_DIALOG: i32 = 4;
pub(crate) const OPENS_LATER: i32 = 3;
pub(crate) const SECRET: i32 = 8;

pub(crate) fn window(title: &str) -> Option<HWND> {
    // SAFETY: the names outlive the call.
    unsafe { FindWindowW(w!("ContractForm"), &HSTRING::from(title)) }.ok()
}

pub(crate) fn field(title: &str) -> HWND {
    // SAFETY: takes a handle and a number.
    unsafe { GetDlgItem(window(title), 1) }.unwrap()
}

pub(crate) fn text(title: &str) -> String {
    let mut words = [0u16; 100];
    let (most, to) = (Some(WPARAM(words.len())), Some(LPARAM(words.as_mut_ptr() as isize)));
    // SAFETY: Windows itself carries this message's text from another program, and the buffer is passed with its length.
    let n = unsafe { SendMessageW(field(title), WM_GETTEXT, most, to) }.0;
    String::from_utf16_lossy(&words[..n as usize])
}

/// The form's windows, the first on top.
pub(crate) fn order() -> Vec<isize> {
    let (mut found, mut last) = (Vec::new(), None);
    // SAFETY: the names outlive the call.
    while let Ok(next) = unsafe { FindWindowExW(None, last, w!("ContractForm"), None) } {
        found.push(next.0 as isize);
        last = Some(next);
    }
    found
}

/// Whether a window is in front all the while.
pub(crate) struct Watch(Arc<AtomicBool>, JoinHandle<bool>);

impl Watch {
    pub(crate) fn new(window: HWND) -> Watch {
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

    pub(crate) fn stayed(self) -> bool {
        self.0.store(false, SeqCst);
        self.1.join().unwrap()
    }
}

/// The app with its two windows, the person's other app in front, and an agent that hasn't done anything yet.
pub(crate) struct Scene {
    pub(crate) form: Form,
    pub(crate) someone: HWND,
    pub(crate) folder: PathBuf,
    pub(crate) engine: Engine,
    pub(crate) call: Call<'static>,
}

pub(crate) fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

pub(crate) fn scene(name: &str) -> Scene {
    scene_of(name, "two")
}

/// The same with an app that shows something else.
pub(crate) fn scene_of(name: &str, shows: &str) -> Scene {
    // The agent starts it again in some, which goes only from where apps get installed.
    let programs = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Programs");
    let folder = programs.join(format!("thirdhand-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let form = open(&folder, 0, shows);
    let someone = shown(form.front().unwrap());
    // It asks for the front once more by itself, and a click that comes sooner is undone by that.
    pause(1000);
    let (engine, call) = at_full();
    Scene { form, someone, folder, engine, call }
}

pub(crate) fn comes(window: HWND) {
    // SAFETY: a window of the test's form, and the message carries nothing.
    unsafe { SendMessageW(window, WM_APP, None, None) };
}

impl Scene {
    pub(crate) fn act(&self, steps: Value) -> String {
        self.engine.act(&self.call, "Contract", &steps).text
    }
    pub(crate) fn key(&self, key: &str) -> String {
        self.act(json!([{ "do": "press", "target": key }]))
    }
    pub(crate) fn click(&self, on: &str) -> String {
        self.act(json!([{ "do": "click", "target": on }]))
    }
    pub(crate) fn mine(&self) {
        let out = self.act(json!([{ "do": "type", "target": "Name", "text": "mine" }]));
        assert_eq!(text("Contract"), "mine", "{out}");
    }
    pub(crate) fn cut(&self) -> String {
        self.act(json!([{ "do": "menu", "target": "Edit > Cut" }]))
    }
    /// The agent has the app brought in front, which lasts as long as these keys take.
    pub(crate) fn in_front(&self, keys: &[&str]) -> String {
        let mut steps = vec![json!({ "do": "front" })];
        steps.extend(keys.iter().map(|key| json!({ "do": "press", "target": key })));
        let out = self.act(json!(steps));
        assert!(out.contains("confirmed: front"), "it didn't come in front: {out}");
        out
    }
    /// The app, which is in front, shows this window of its own over the others.
    pub(crate) fn comes(&self, title: &str) {
        comes(window(title).unwrap());
        self.is_there(title);
    }
    pub(crate) fn is_there(&self, title: &str) {
        // SAFETY: takes nothing.
        wait(&self.form.hands, title, || Some(unsafe { GetForegroundWindow() }) == window(title));
        pause(300);
    }
    /// The person clicks something there, which brings that window in front.
    pub(crate) fn they_click(&self, title: &str, control: i32) {
        let mut r = RECT::default();
        // SAFETY: the rectangle lives here.
        unsafe { GetWindowRect(GetDlgItem(window(title), control).unwrap(), &mut r) }.unwrap();
        click((r.right - 20, (r.top + r.bottom) / 2));
        self.is_there(title);
    }
    pub(crate) fn they_click_its_title(&self, title: &str) {
        let mut r = RECT::default();
        // SAFETY: the rectangle lives here.
        unsafe { GetWindowRect(window(title).unwrap(), &mut r) }.unwrap();
        click((r.left + 60, r.top + 12));
        self.is_there(title);
    }
    /// The person goes back to their other app.
    pub(crate) fn they_leave(&self) {
        click_in(self.someone);
        // SAFETY: takes nothing.
        wait(&self.form.hands, "their app", || unsafe { GetForegroundWindow() } == self.someone);
        pause(300);
    }
    pub(crate) fn ends(&mut self) {
        let mut app = self.form.apps.remove(0);
        app.kill().and_then(|()| app.wait()).unwrap();
        wait(&self.form.hands, "its end", || window("Contract").is_none());
    }
    /// The app ends, and the agent starts it again with a file, whose kind says what it shows.
    pub(crate) fn starts(&mut self, kind: &str) -> String {
        self.ends();
        let out = self.opens(kind);
        assert!(window("Contract").is_some(), "it wasn't started: {out}");
        out
    }
    pub(crate) fn opens(&self, kind: &str) -> String {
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
            // Not sent: its loop would go on to wait for a message, and never see that the window is gone.
            // SAFETY: a window of the test's form, which ends with it.
            let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            pause(50);
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The texts decide, and then the answer.
pub(crate) fn kept(out: &str, why: &str, texts: &[(&str, &str)]) {
    for (title, words) in texts {
        assert_eq!(text(title), *words, "in {title}: {out}");
    }
    assert!(out.contains(why), "{out}");
}

pub(crate) fn went(out: &str, title: &str, words: &str) {
    pause(300);
    assert_eq!(text(title), words, "in {title}: {out}");
    assert!(![THEIRS, ELSEWHERE, DRAFT].iter().any(|no| out.contains(no)), "{out}");
}
