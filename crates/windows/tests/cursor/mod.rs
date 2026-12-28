//! An app that says only in front where its cursor is: what is pasted or pressed there goes by that, and never into a
//! password.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Mutex;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, Where, Whose};
use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_X;

use crate::person::tap;
use crate::scene::*;

/// What the person has copied.
fn copied(words: &str) {
    let mut clip = Command::new("clip.exe").stdin(Stdio::piped()).spawn().unwrap();
    clip.stdin.take().unwrap().write_all(words.as_bytes()).unwrap();
    assert!(clip.wait().unwrap().success());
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
    // The form says it when it is changed, and keeps the cursor there when the app comes in front again.
    s.they_leave();
    s.they_click("Theirs", FIELD);
    s.comes("Contract");
    tap(VK_X);
    pause(300);
    assert_eq!(text("Contract"), "the password changed", "the test's form doesn't have the cursor there");
    s.they_leave();
    pause(2200);
    for paste in pastes() {
        for steps in ways(&paste) {
            s.mine();
            let out = s.act(steps.clone());
            pause(300);
            assert_eq!(text("Contract"), "mine", "{steps}: {out}");
            assert!(out.contains("password"), "it wasn't refused for that: {steps}: {out}");
        }
    }
}

/// Answers with this, and keeps what was asked.
struct Says(Said, Mutex<Vec<String>>);
impl Ask for Says {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.what.clone());
        self.0
    }
}

/// Where the agent may be in the app, and is asked about for the rest.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_that_is_asked_about_goes_only_after_a_yes() {
    for (says, left) in [(Said::No, "mine"), (Said::Once, "min")] {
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
        let person: &'static Says = Box::leak(Box::new(Says(says, Mutex::default())));
        s.call.caller = Caller { agent, kept: vec![here], ..Caller::at(Level::Ask) };
        s.call.person = person;
        let out = s.key("shift+backspace");
        pause(300);
        let asked = person.1.lock().unwrap().clone();
        println!("{says:?}: {asked:?}: {out}");
        assert_eq!(text("Contract"), left, "{asked:?}: {out}");
        assert_eq!(text("Theirs"), "their words", "{asked:?}: {out}");
        assert!(asked.len() == 1, "{asked:?}: {out}");
    }
}
