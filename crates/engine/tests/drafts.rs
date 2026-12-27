//! One draft says what goes along with a step: the question tells it, a change of it is asked about again, and the
//! receipt repeats it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;
use std::time::Duration;

use common::{Desk, ONCE_MORE};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Outcome};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role};
use serde_json::{Value, json};

/// Says yes to everything, and does this to the window before each answer, as long as there is something.
struct Yes<'a>(&'a Desk, Mutex<Vec<Does>>, Mutex<Vec<String>>);

impl Ask for Yes<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.2.lock().unwrap().push(question.what.clone());
        if let Some(change) = self.1.lock().unwrap().pop() {
            self.0.fake.world().by_itself(1, Duration::ZERO, change);
            self.0.fake.pass(Duration::from_millis(10));
        }
        Said::Once
    }
}

/// A message to Ana, with a file and what it costs.
fn message() -> Desk {
    let mut secret = w(Role::Field, "Password for the file");
    secret.control.secure = true;
    let widgets = vec![
        w(Role::Window, "New message"),
        w(Role::Field, "To").holds("ana@example.org"),
        w(Role::Area, "Message").holds("The plan is ready."),
        w(Role::Button, "plan.pdf"),
        w(Role::Checkbox, "Ask for a receipt"),
        w(Role::Text, "Postage: $2.50"),
        secret,
        w(Role::Button, "Send").does(vec![Does::Record("sent to {2}".into())]),
    ];
    desk(widgets)
}

fn desk(widgets: Vec<Widget>) -> Desk {
    Desk::new(vec![FakeApp::new(1, "Post", widgets)])
}

/// What came of the steps, and what was asked.
fn act(desk: &Desk, changes: Vec<Does>, steps: &Value) -> (Outcome, Vec<String>) {
    let person = Yes(desk, Mutex::new(changes), Mutex::default());
    let call = Call { person: &person, ..desk.call() };
    let out = desk.engine.act(&call, "Post", steps);
    (out, person.2.into_inner().unwrap())
}

fn send() -> Value {
    json!([{"do": "click", "target": "Send"}])
}

#[track_caller]
fn has(text: &str, all: &[&str]) {
    let missing: Vec<_> = all.iter().filter(|t| !text.contains(**t)).collect();
    assert!(missing.is_empty(), "no {missing:?} in:\n{text}");
}

const GOES: [&str; 6] = [
    "“To”: “ana@example.org”",
    "“Message”: “The plan is ready.”",
    "“plan.pdf”",
    "“Ask for a receipt” off",
    "$2.50",
    "Couldn't be read: “Password for the file”",
];

#[test]
fn the_question_and_the_receipt_say_the_same() {
    let desk = message();
    let (out, asked) = act(&desk, vec![], &send());
    assert_eq!(asked.len(), 1);
    has(&asked[0], &GOES);
    let line = out.text.lines().find(|l| l.contains("step 1: it went with ")).unwrap();
    has(line, &GOES);
    assert_eq!(desk.record(), ["sent to ana@example.org"]);
    // Nobody has to be asked for it to be told.
    let mut desk = message();
    desk.caller = Caller::at(Level::Full);
    // A sum beside it has to be allowed as well, and is.
    let (out, asked) = act(&desk, vec![], &send());
    assert!(asked.is_empty(), "{asked:?}");
    has(&out.text, &GOES);
}

/// Whoever says yes to the second question gets what that one says.
#[test]
fn what_changed_is_asked_about_again() {
    let desk = message();
    let other = Does::Say(2, "everyone@example.org".into());
    let (out, asked) = act(&desk, vec![other], &send());
    assert_eq!(asked.len(), 2, "{}", out.text);
    assert!(!asked[0].starts_with(ONCE_MORE) && asked[1].starts_with(ONCE_MORE));
    has(&asked[1], &["“To”: “everyone@example.org”"]);
    has(&out.text, &["it went with $2.50. With “To”: “everyone@example.org”"]);
    assert_eq!(desk.record(), ["sent to everyone@example.org"]);
}

/// Nobody is asked for ever.
#[test]
fn what_keeps_changing_is_not_done() {
    let desk = message();
    let changes = ["a", "b", "c", "d"].map(|name| Does::Say(2, format!("{name}@example.org")));
    let (out, asked) = act(&desk, changes.to_vec(), &send());
    assert_eq!(asked.len(), 2);
    has(&out.text, &["so their yes was for something else"]);
    assert!(out.failed && desk.record().is_empty());
}

/// What this call filled in, and the window no longer shows, may go along too.
#[test]
fn what_was_filled_in_and_is_out_of_sight_is_said_to_be() {
    let widgets = || {
        let field = w(Role::Field, "Reference").hears(vec![Does::Show(2, false)]);
        vec![
            w(Role::Window, "New message"),
            field,
            w(Role::Button, "Send").does(vec![Does::Record("sent".into())]),
        ]
    };
    let steps = json!([{"do": "type", "target": "Reference", "text": "Invoice 7"}, {"do": "click", "target": "Send"}]);
    let desk = desk(widgets());
    let (out, asked) = act(&desk, vec![], &steps);
    assert_eq!(asked.len(), 1, "{}", out.text);
    let gone = "Couldn't be read: “Reference”: “Invoice 7”";
    has(&asked[0], &[gone]);
    has(&out.text, &[gone]);
}

/// What the agent may not hear of a page it doesn't hear from the receipt.
#[test]
fn a_receipt_does_not_tell_of_a_closed_page() {
    let widgets = vec![
        w(Role::Window, "Shop"),
        w(Role::Page, "Shop").at("https://example.com/"),
        w(Role::Field, "To").holds("ana@example.org").at("https://example.com/"),
        w(Role::Button, "Send").at("https://example.com/"),
        w(Role::Page, "Bank").at("https://bank.example.org/"),
        w(Role::Text, "").holds("Your secret balance is 12").at("https://bank.example.org/"),
    ];
    let desk = desk(widgets);
    desk.fake.world().apps[0].app.kind = Kind::Browser;
    let (out, _) = act(&desk, vec![], &send());
    assert!(!out.text.contains("secret"), "{}", out.text);
    has(&out.text, &["it went with what isn't all shown to you"]);
}
