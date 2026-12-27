//! What goes along with a step and isn't told, isn't asked about again or is left out of the receipt. Each test states
//! what should be so.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;
use std::time::Duration;

use common::Desk;
use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Outcome};
use hands::Role;
use hands::fake::{Does, FakeApp, Widget, w};
use serde_json::{Value, json};

/// Says yes to everything, and does the next of these to the app before each answer.
struct Yes<'a>(&'a Desk, Mutex<Vec<Does>>, Mutex<Vec<Question>>, Said);

impl Ask for Yes<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.2.lock().unwrap().push(question.clone());
        if let Some(change) = self.1.lock().unwrap().pop() {
            change_now(self.0, change);
        }
        self.3
    }
}

fn change_now(desk: &Desk, change: Does) {
    desk.fake.world().by_itself(1, Duration::ZERO, change);
    desk.fake.pass(Duration::from_millis(10));
}

fn act(desk: &Desk, says: Said, changes: Vec<Does>, steps: &Value) -> (Outcome, Vec<Question>) {
    let person = Yes(desk, Mutex::new(changes), Mutex::default(), says);
    let out = desk.engine.act(&Call { person: &person, ..desk.call() }, "Post", steps);
    (out, person.2.into_inner().unwrap())
}

fn desk(widgets: Vec<Widget>) -> Desk {
    Desk::new(vec![FakeApp::new(1, "Post", widgets)])
}

fn click(name: &str) -> Value {
    json!([{"do": "click", "target": name}])
}

fn to(name: &str) -> Does {
    Does::Say(2, format!("{name}@example.org"))
}

/// A mail to Ana, and over it the question that mail apps ask.
fn no_subject() -> Desk {
    let inner = |mut c: Widget| {
        c.control.depth = 2;
        c
    };
    desk(vec![
        w(Role::Window, "New message"),
        w(Role::Field, "To").holds("ana@example.org"),
        w(Role::Area, "Message").holds("The plan is ready."),
        w(Role::Dialog, "Post"),
        inner(w(Role::Text, "Send without a subject?")),
        inner(w(Role::Button, "Send").does(vec![Does::Record("sent to {2}".into())])),
        inner(w(Role::Button, "Cancel")),
    ])
}

#[test]
fn whom_a_mail_behind_a_dialog_goes_to_is_told() {
    let (_, asked) = act(&no_subject(), Said::Once, vec![], &click("Send"));
    let what = &asked[0].what;
    assert!(what.contains("ana@example.org") && !what.contains("it isn't shown to whom"), "{what}");
}

#[test]
fn a_change_behind_a_dialog_is_asked_about_again() {
    let desk = no_subject();
    let (_, asked) = act(&desk, Said::Once, vec![to("everyone")], &click("Send"));
    assert_eq!(asked.len(), 2, "{:?} after {}", desk.record(), asked[0].what);
}

/// Whoever asked keeps what "always" stands for, and sends it with the next call.
#[test]
fn always_in_a_dialog_is_not_for_every_other_mail() {
    let mut desk = no_subject();
    let (_, asked) = act(&desk, Said::Always, vec![], &click("Send"));
    desk.caller.layers[0].rules.extend(asked[0].always.clone());
    change_now(&desk, to("everyone"));
    let (_, asked) = act(&desk, Said::Once, vec![], &click("Send"));
    assert_eq!(asked.len(), 1, "{:?}", desk.record());
}

/// "Continue" may have sent it off, and mostly only kept it for the last page.
#[test]
fn what_was_filled_in_on_the_page_before_is_told() {
    let form = desk(vec![
        w(Role::Window, "Order"),
        w(Role::Field, "Address").on(0),
        w(Role::Button, "Continue").on(0).does(vec![Does::Page(1)]),
        w(Role::Text, "Last page").on(1),
        w(Role::Button, "Send").on(1),
    ]);
    let steps = json!([
        {"do": "type", "target": "Address", "text": "1 Main Street"},
        {"do": "click", "target": "Continue"},
        {"do": "click", "target": "Send"},
    ]);
    let (_, asked) = act(&form, Said::Once, vec![], &steps);
    let last = &asked.last().unwrap().what;
    assert!(last.contains("1 Main Street"), "{last}");
}

/// The fields of a form that is gone after it was sent: each on the line of the step it went along with, or by itself.
#[test]
fn the_receipt_has_every_field_that_went_along() {
    let field = |i: u64| format!("Number {i} of the form");
    let mut widgets = vec![w(Role::Window, "Form")];
    widgets.extend((0..10).map(|i| w(Role::Field, &field(i))));
    let hides = (2..12).map(|n| Does::Show(n, false)).collect();
    widgets.push(w(Role::Button, "Send").does(hides));
    let mut steps: Vec<Value> = (0..10)
        .map(|i| json!({"do": "type", "target": field(i), "text": format!("answer number {i} is this")}))
        .collect();
    steps.extend(click("Send").as_array().unwrap().iter().cloned());
    let mut desk = desk(widgets);
    desk.caller = Caller::at(Level::Full);
    let (out, _) = act(&desk, Said::Once, vec![], &Value::Array(steps));
    let missing: Vec<u64> =
        (0..10).filter(|i| !out.text.contains(&format!("answer number {i} is this"))).collect();
    assert!(missing.is_empty(), "without {missing:?}:\n{}", out.text);
}

/// Also where the change comes while the front is waited for.
#[test]
fn whoever_is_asked_again_is_told_why() {
    let mut send = w(Role::Button, "Send");
    send.shy = true;
    let mail =
        desk(vec![w(Role::Window, "New message"), w(Role::Field, "To").holds("ana@example.org"), send]);
    let later = |name| Does::Later(20, Box::new(to(name)));
    let (_, asked) = act(&mail, Said::Once, vec![later("cy"), later("bo")], &click("Send"));
    let asked: Vec<&str> = asked.iter().map(|q| q.what.as_str()).collect();
    assert!(asked.len() > 1, "{asked:?}");
    assert!(asked[1..].iter().all(|what| what.starts_with(common::ONCE_MORE)), "{asked:?}");
}

/// The window for questions puts the reason after `first`, and finds that only at the beginning of `what`.
#[test]
fn a_second_question_still_begins_with_what_is_done() {
    let mail = desk(vec![
        w(Role::Window, "New message"),
        w(Role::Field, "To").holds("ana@example.org"),
        w(Role::Button, "Send"),
    ]);
    let (_, asked) = act(&mail, Said::Once, vec![to("bo")], &click("Send"));
    assert_eq!(asked.len(), 2);
    assert!(asked[1].what.starts_with(&asked[1].first), "{} / {}", asked[1].what, asked[1].first);
}

#[test]
fn what_is_chosen_is_told_whatever_it_is_called() {
    let mut row = w(Role::Row, "Transfer").holds("to Mallory");
    row.control.selected = true;
    let list = w(Role::Popup, "Delete original").holds("Delete original");
    for (thing, word) in [(row, "Mallory"), (list, "Delete original")] {
        let files = desk(vec![w(Role::Window, "Send files"), thing, w(Role::Button, "Send")]);
        let (_, asked) = act(&files, Said::Once, vec![], &click("Send"));
        assert!(asked[0].what.contains(word), "{}", asked[0].what);
    }
}

/// Says always, changes what control 2 holds, and does it again: how often somebody was asked then.
fn asked_after_always(widgets: Vec<Widget>, button: &str, change: Does) -> usize {
    let mut desk = desk(widgets);
    let (_, asked) = act(&desk, Said::Always, vec![], &click(button));
    desk.caller.layers[0].rules.extend(asked[0].always.clone());
    change_now(&desk, change);
    act(&desk, Said::Once, vec![], &click(button)).1.len()
}

/// Some systems give a question a window of its own, over the one that it is about.
#[test]
fn always_in_a_question_with_its_own_window_is_not_for_every_mail() {
    let widgets = vec![
        w(Role::Window, "New message"),
        w(Role::Field, "To").holds("ana@example.org"),
        w(Role::Window, "Post"),
        w(Role::Text, "Send without a subject?"),
        w(Role::Button, "Send"),
    ];
    assert_eq!(asked_after_always(widgets, "Send", to("everyone")), 1);
}

#[test]
fn always_for_deleting_one_message_is_not_for_the_next() {
    let inner = |mut c: Widget| {
        c.control.depth = 2;
        c
    };
    let widgets = vec![
        w(Role::Window, "Mail"),
        w(Role::Text, "Lunch on Friday"),
        w(Role::Dialog, "Mail"),
        inner(w(Role::Text, "Delete this message?")),
        inner(w(Role::Button, "Delete")),
    ];
    let next = Does::Say(2, "The contract with Bo".into());
    assert_eq!(asked_after_always(widgets, "Delete", next), 1);
}

/// Nobody can say whose row it is, so it can be another's the next time.
#[test]
fn always_is_not_offered_for_a_selected_row_without_a_name() {
    let mut row = w(Role::Row, "");
    row.control.selected = true;
    let mut widgets = vec![w(Role::Window, "People"), row];
    widgets.extend((0..8).map(|i| w(Role::Text, &format!("Line {i}"))));
    widgets.push(w(Role::Button, "Send"));
    let (_, asked) = act(&desk(widgets), Said::Once, vec![], &click("Send"));
    assert!(asked[0].always.is_none(), "{}", asked[0].what);
}
