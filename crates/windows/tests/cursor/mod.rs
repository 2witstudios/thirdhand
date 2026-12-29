//! An app that says only in front where its cursor is: what is pasted or pressed there goes by that, and never into a
//! password.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Mutex;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, Where, Whose};
use serde_json::{Value, json};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_X;
use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, SendMessageW, WM_APP, WM_SETTEXT};
use windows::core::w;

use crate::person::tap;
use crate::scene::*;

/// What the person has copied.
fn copied(words: &str) {
    let mut clip = Command::new("clip.exe").stdin(Stdio::piped()).spawn().unwrap();
    clip.stdin.take().unwrap().write_all(words.as_bytes()).unwrap();
    assert!(clip.wait().unwrap().success());
}

/// The app moves its own cursor there, and has it there whenever it is in front.
fn cursor_goes_to(control: i32) {
    // SAFETY: a window of the test's form, and the message carries a number.
    unsafe { SendMessageW(window("Contract").unwrap(), WM_APP + 1, Some(WPARAM(control as usize)), None) };
}

/// By its keys, and as the item itself.
fn pastes() -> [Value; 2] {
    [json!({ "do": "press", "target": "ctrl+v" }), json!({ "do": "menu", "target": "Edit > Paste" })]
}

/// The step alone, and right after the app was brought in front.
fn ways(step: &Value) -> [Value; 2] {
    [json!([step]), json!([{ "do": "front" }, step])]
}

#[test]
#[ignore = "opens windows and takes the front"]
fn a_paste_goes_into_the_field_with_the_cursor() {
    let s = scene("paste");
    copied("copied");
    for paste in pastes() {
        for steps in ways(&paste) {
            s.act(json!([{ "do": "type", "target": "Name", "text": "" }]));
            s.mine();
            let out = s.act(steps.clone());
            pause(300);
            let now = text("Contract");
            assert!(now.contains("copied"), "{steps}: {now}: {out}");
            assert_eq!(text("Theirs"), "their words", "{steps}: {out}");
        }
    }
}

#[test]
#[ignore = "opens windows and takes the front"]
fn nothing_is_pasted_into_a_password() {
    let s = scene("secret");
    copied("copied");
    s.they_click("Contract", SECRET);
    tap(VK_X);
    pause(300);
    assert_eq!(text("Contract"), "the password changed", "the form doesn't say it when it is changed");
    s.they_leave();
    pause(2200);
    for paste in pastes() {
        for steps in ways(&paste) {
            s.mine();
            cursor_goes_to(SECRET);
            let out = s.act(steps.clone());
            pause(300);
            assert_eq!(text("Contract"), "mine", "{steps}: {out}");
            assert!(out.contains("in a password field"), "it wasn't refused for that: {steps}: {out}");
        }
    }
}

/// Something has the cursor that isn't among the controls, here a mere word. Keys that put in no text go all the same.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_command_goes_where_what_has_the_cursor_isnt_shown() {
    let s = scene("unshown");
    s.mine();
    cursor_goes_to(WORD);
    let letter = s.key("x");
    assert!(letter.contains("can't be told what the cursor is in"), "{letter}");
    let out = s.key("ctrl+n");
    pause(300);
    assert!(window("New").is_some(), "it didn't get there: {out}");
    assert_eq!((text("Contract"), text("Theirs")), ("mine".into(), "their words".into()), "{letter}, {out}");
}

/// Answers with this, and keeps what was asked.
struct Says(Said, Mutex<Vec<String>>);
impl Ask for Says {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.what.clone());
        self.0
    }
}

/// The cursor is on a button whose name says something final. The app says so only in front, and the person is asked with
/// that name.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_on_a_button_goes_only_after_a_yes() {
    for (says, goes) in [(Said::No, false), (Said::Once, true)] {
        let mut s = scene("asked");
        let agent = Some(Whose::Connection(1));
        let here = Rule {
            id: "here".into(),
            answer: Answer::Allow,
            what: None,
            place: Some(Where::AnyApp),
            control: None,
            exactly: None,
            until: None,
            times: None,
        };
        s.mine();
        // SAFETY: a control of the test's form, and the words outlive the call.
        let button = unsafe { GetDlgItem(window("Contract"), OPENS_LATER) }.unwrap();
        // SAFETY: as above.
        unsafe { SendMessageW(button, WM_SETTEXT, None, Some(LPARAM(w!("Publish").as_ptr() as isize))) };
        cursor_goes_to(OPENS_LATER);
        let person: &'static Says = Box::leak(Box::new(Says(says, Mutex::default())));
        s.call.caller = Caller { agent, kept: vec![here], ..Caller::at(Level::Ask) };
        s.call.person = person;
        let out = s.key("space");
        // It opens a window 2.5 s later.
        pause(3500);
        let asked = person.1.lock().unwrap().clone();
        assert_eq!(window("Later").is_some(), goes, "{asked:?}: {out}");
        assert!(asked.len() == 1 && asked[0].contains("Publish"), "{asked:?}: {out}");
        let texts = (text("Contract"), text("Theirs"));
        assert_eq!(texts, ("mine".into(), "their words".into()), "{asked:?}: {out}");
    }
}
