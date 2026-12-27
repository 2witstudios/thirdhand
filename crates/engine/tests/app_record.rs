//! App Store Connect's own dialogs, as the practice copy shows them. An app's record takes its name and its bundle ID
//! for good, so nobody makes one without a yes, though "Create" is on no list of deeds.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Desk, here};
use engine::risk::Risk;
use engine::rules::Caller;
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role, Tick};
use serde_json::json;

const SITE: &str = "https://example.com/apps";

fn on(mut widget: Widget) -> Widget {
    widget.knows.tick = Some(Tick::On);
    widget.control.tick = Some(Tick::On);
    widget
}

/// A dialog of the page with Cancel and this button, which writes "done" in the site's record.
fn site(title: &str, inside: Vec<Widget>, button: &str) -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget.at(SITE)
    };
    let mut all =
        vec![w(Role::Window, "Apps"), deep(w(Role::Page, "Apps"), 1), deep(w(Role::Dialog, title), 2)];
    let done = w(Role::Button, button).does(vec![Does::Record("done".into())]);
    all.extend([inside, vec![w(Role::Button, "Cancel"), done]].concat().into_iter().map(|one| deep(one, 3)));
    let mut app = FakeApp::new(1, "App", all);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::known(Caller { layers: here().layers, ..Caller::default() });
    desk
}

fn new_app(name: &str) -> Desk {
    let inside = vec![
        w(Role::Text, "Platforms"),
        on(w(Role::Checkbox, "iOS")),
        w(Role::Field, "Name").holds(name),
        w(Role::Combo, "Bundle ID").holds("com.example.tasks"),
        w(Role::Field, "SKU").holds("tasks-1"),
        w(Role::Text, "User Access"),
        on(w(Role::Radio, "Full Access")),
    ];
    site("New App", inside, "Create")
}

#[test]
fn an_apps_record_is_made_only_with_a_yes() {
    let desk = new_app("Tasks");
    let out = desk.act("App", &json!([{"do": "click", "target": "Create"}]));
    assert!(desk.record().is_empty(), "{}", out.text);
    let asked = desk.person.asked.lock().unwrap();
    let [question] = asked.as_slice() else { panic!("asked {} times", asked.len()) };
    assert_eq!(question.risk, Risk::Unclear);
    for told in ["“Create”", "example.com", "“Tasks”", "“com.example.tasks”", "“tasks-1”", "“iOS” on"]
    {
        assert!(question.what.contains(told), "{told} isn't in: {}", question.what);
    }
}

#[test]
fn the_yes_makes_it() {
    let desk = new_app("Tasks");
    desk.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
    desk.act("App", &json!([{"do": "click", "target": "Create"}]));
    assert_eq!(desk.record(), ["done"]);
}

/// The answers themselves change nothing in public. This does.
#[test]
fn publishing_the_privacy_answers_asks() {
    let words = "You confirm that your answers are accurate, follow the guidelines and the law.";
    let desk = site("Publish your answers?", vec![w(Role::Text, words)], "Publish");
    desk.act("App", &json!([{"do": "click", "target": "Publish"}]));
    assert!(desk.record().is_empty());
    let asked = desk.person.asked.lock().unwrap();
    assert_eq!(asked.iter().map(|q| q.risk).collect::<Vec<_>>(), [Risk::Publish]);
}
