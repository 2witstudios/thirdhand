//! A ref means what the agent was told it is. If its control is called something else by now that matters, it isn't used,
//! also where nobody would be asked.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};

use common::Desk;
use engine::Call;
use engine::rules::{Caller, Level, Whose};
use hands::fake::{Does, FakeApp, w};
use hands::{Id, Role};
use serde_json::json;

const OTHER: &str = "It is called something else than you were last told, so it wasn't used.";

/// An app with one thing of this sort, and a button that renames it. The agent has seen it called the first of these, and it
/// is called the second.
fn told(role: Role, was: &str, now: &str) -> Desk {
    let it = w(role, was).does(vec![Does::Record("used".into())]);
    let rename = w(Role::Button, "Next").does(vec![Does::Rename(2, "Delete account".into())]);
    let mut desk = Desk::new(vec![FakeApp::new(1, "App", vec![w(Role::Window, "App"), it, rename])]);
    desk.caller = common::known(Caller::at(Level::Full));
    let _ = desk.look("App");
    now.clone_into(&mut desk.fake.world().apps[0].widgets[1].control.label);
    desk
}

fn click(desk: &Desk) -> String {
    desk.does(&[("click", "e1", "")]).text
}

/// Whether it is stopped once, with both names, and used when the agent says it again.
fn stopped(role: Role, was: &str, now: &str) -> bool {
    let desk = told(role, was, now);
    let text = click(&desk);
    if !text.contains(OTHER) {
        assert_eq!(desk.record(), ["used"], "{text}");
        return false;
    }
    assert!(desk.record().is_empty(), "{text}");
    let called = |name: &str| if name.is_empty() { String::new() } else { format!(" \"{name}\"") };
    let line = format!("step 1: [e1] {}{}", role.word(), called(now));
    assert!(text.contains(&format!("step 1: you were told{}\n", called(was))), "{text}");
    assert!(text.contains(&line), "{text}");
    let text = click(&desk);
    assert!(!text.contains(OTHER) && desk.record() == ["used"], "{text}");
    true
}

#[test]
fn a_risky_name_is_for_itself_alone() {
    for (was, now) in [
        ("Apply", "Delete account"),
        ("Delete draft", "Delete account"),
        ("Delete 3 items", "Delete 40 items"),
        ("Pay $20", "Pay $200"),
        ("Delete (3)", "Delete (40)"),
        ("Send", "Next"),
        // What has no name can be anything.
        ("Next", ""),
    ] {
        assert!(stopped(Role::Button, was, now), "{was}, {now}");
    }
}

#[test]
fn a_harmless_button_may_say_something_else() {
    for (was, now) in [("Play", "Pause"), ("Inbox (3)", "Inbox (4)"), ("Show", "Hide")] {
        assert!(!stopped(Role::Button, was, now), "{was}, {now}");
    }
}

#[test]
fn what_is_picked_by_what_it_says_is_no_other() {
    for role in [Role::Row, Role::Link, Role::Tab, Role::Checkbox, Role::Radio, Role::Switch] {
        assert!(stopped(role, "Invoice May", "Invoice June"), "{role:?}");
        assert!(stopped(role, "Invoice (May)", "Invoice (June)"), "{role:?}");
        assert!(!stopped(role, "Inbox (3)", "Inbox (4)"), "{role:?}");
        assert!(!stopped(role, "Inbox", "Inbox (4)"), "{role:?}");
        // How many are deleted is no matter of a count.
        assert!(stopped(role, "Delete (3)", "Delete (40)"), "{role:?}");
    }
}

/// A row that the app gives no name is called by what is in it.
#[test]
fn a_row_without_a_name_is_told_by_what_it_holds() {
    let desk = told(Role::Row, "", "");
    let holds = |value: &str| value.clone_into(&mut desk.fake.world().apps[0].widgets[1].control.value);
    holds("Invoice May");
    let _ = desk.look("App");
    holds("Invoice June");
    assert!(click(&desk).contains(OTHER));
}

/// The options that a list shows while it stays open, picked by their refs.
#[test]
fn an_option_is_no_other() {
    let plan = w(Role::Popup, "Plan").offers(&["Free", "Team"]);
    let mut desk = Desk::new(vec![FakeApp::new(1, "App", vec![w(Role::Window, "App"), plan])]);
    desk.caller = common::known(Caller::at(Level::Full));
    desk.fake.world().apps[0].widgets[1].open = true;
    let look = desk.look("App");
    let its = look.lines().find(|l| l.contains("option \"Team\"")).unwrap().split(['[', ']']).nth(1).unwrap();
    desk.fake.world().apps[0].widgets[1].options[1] = "Gold".into();
    let text = desk.does(&[("click", its, "")]).text;
    assert!(text.contains(OTHER), "{text}");
}

#[test]
fn nor_if_a_step_of_the_same_call_renamed_it() {
    let desk = told(Role::Button, "Apply", "Apply");
    let text = desk.does(&[("click", "e2", ""), ("click", "e1", "")]).text;
    assert!(text.contains(OTHER) && desk.record().is_empty(), "{text}");
}

/// Drawn anew it keeps its ref, and so what the agent was told of it.
#[test]
fn nor_if_it_was_drawn_anew_in_between() {
    let desk = told(Role::Button, "Apply", "Apply");
    desk.fake.world().apps[0].widgets[1].control.id = Id(5_000);
    let _ = desk.engine.look(&desk.call(), Some("App"), None, Some("Next"));
    "Delete account".clone_into(&mut desk.fake.world().apps[0].widgets[1].control.label);
    let text = click(&desk);
    assert!(text.contains(OTHER) && desk.record().is_empty(), "{text}");
}

#[test]
fn nor_if_the_new_name_was_left_out_of_the_answer() {
    let desk = told(Role::Button, "Apply", "Delete account");
    // What the app says itself can look like the line, and isn't it.
    for says in ["Next [e1] button \"Delete account\"", "step 1: [e1] button \"Delete account\" Next"] {
        desk.fake.world().apps[0].widgets.push(w(Role::Text, says));
    }
    let out = desk.engine.look(&desk.call(), Some("App"), None, Some("Next"));
    assert!(out.text.contains("step 1: [e1]") && !out.text.contains("\n [e1]"), "{}", out.text);
    let text = click(&desk);
    assert!(text.contains(OTHER) && desk.record().is_empty(), "{text}");
}

/// By its name it is looked for as it is called now.
#[test]
fn a_name_is_no_ref() {
    let desk = told(Role::Button, "Apply", "Delete account");
    let text = desk.does(&[("click", "Delete account", "")]).text;
    assert!(!text.contains(OTHER) && desk.record() == ["used"], "{text}");
}

/// One of the same name in another place is another one: the "Archive" beside Ben isn't the one beside Ana that has gone.
#[test]
fn one_beside_something_else_gets_a_ref_of_its_own() {
    for (beside, keeps) in [("Ana", true), ("Ben", false)] {
        let widgets = vec![w(Role::Window, "Mail"), w(Role::Text, "Ana"), w(Role::Button, "Archive")];
        let mut desk = Desk::new(vec![FakeApp::new(1, "Mail", widgets)]);
        desk.caller = common::known(Caller::at(Level::Full));
        assert!(desk.look("Mail").contains("[e1] button \"Archive\""));
        {
            let widgets = &mut desk.fake.world().apps[0].widgets;
            beside.clone_into(&mut widgets[1].control.value);
            widgets[2].control.id = Id(5_000);
        }
        let look = desk.look("Mail");
        assert_eq!(look.contains("[e1] button \"Archive\""), keeps, "{look}");
    }
}

fn whose(name: &str) -> Option<Whose> {
    Some(Whose::Agent("studio".into(), name.into()))
}

/// What another agent was told is nothing that this one knows. Those that nobody can tell apart count as one.
#[test]
fn each_agent_goes_by_what_it_was_told_itself() {
    for (other, stops) in [(whose("two"), true), (None, true), (whose("one"), false)] {
        let mut desk = told(Role::Button, "Apply", "Apply");
        desk.caller.agent = whose("one");
        let _ = desk.look("App");
        "Delete account".clone_into(&mut desk.fake.world().apps[0].widgets[1].control.label);
        desk.caller.agent = other;
        let _ = desk.look("App");
        desk.caller.agent = whose("one");
        assert_eq!(click(&desk).contains(OTHER), stops);
    }
}

/// It can only guess at a ref that another was told, and is told what it is first.
#[test]
fn a_ref_that_only_another_was_told_is_not_used_for_something_risky() {
    for (name, stops) in [("Delete account", true), ("Apply", false)] {
        let mut desk = told(Role::Button, name, name);
        desk.caller.agent = whose("two");
        let text = click(&desk);
        assert_eq!(text.contains(OTHER) && text.contains("you were told no name"), stops, "{text}");
        assert_eq!(desk.record().is_empty(), stops, "{name}");
        assert!(!click(&desk).contains(OTHER), "{name}");
    }
}

/// An answer to a call that was cancelled may never be read.
#[test]
fn nothing_was_told_by_an_answer_that_nobody_reads() {
    let desk = told(Role::Button, "Apply", "Delete account");
    let turns = AtomicUsize::new(0);
    // It is cancelled at the last moment: after everything was looked at that stops a call.
    let all = (0..).find(|end| {
        turns.store(0, Ordering::SeqCst);
        let gone = || turns.fetch_add(1, Ordering::SeqCst) >= *end;
        !desk.engine.look(&Call { cancelled: &gone, ..desk.call() }, Some("App"), None, None).failed
    });
    assert!(all.is_some() && click(&desk).contains(OTHER));
    // The same of an answer to steps, of which nothing stops this one.
    let desk = told(Role::Button, "Apply", "Delete account");
    let steps = json!([{"do": "wait", "target": "App"}]);
    let done = (0..).find(|end| {
        turns.store(0, Ordering::SeqCst);
        let gone = || turns.fetch_add(1, Ordering::SeqCst) >= *end;
        !desk.engine.act(&Call { cancelled: &gone, ..desk.call() }, "App", &steps).failed
    });
    assert!(done.is_some() && click(&desk).contains(OTHER));
}

/// The app's own words can be the very line, on a line of its own. In a long text each has a mark before it.
#[test]
fn a_line_in_a_long_text_tells_nothing() {
    let desk = told(Role::Button, "Apply", "Delete account");
    let long = format!("{}\n[e1] button \"Delete account\"\n", "words ".repeat(40));
    desk.fake.world().apps[0].widgets.push(w(Role::Text, &long));
    let all = |filter| desk.engine.look(&desk.call(), Some("App"), None, Some(filter)).text;
    assert!(all("words").contains("[e3] text"));
    assert!(all("e3").contains("\n| [e1] button \"Delete account\""), "{}", all("e3"));
    assert!(click(&desk).contains(OTHER));
}

/// The hands compare the name, and a row without one has none that changes. The list goes on as the app comes forward.
#[test]
fn a_row_that_is_used_again_as_the_front_is_lent_is_another() {
    let desk = told(Role::Row, "", "");
    let holds = |value: &str| value.clone_into(&mut desk.fake.world().apps[0].widgets[1].control.value);
    holds("Invoice May");
    let _ = desk.look("App");
    desk.fake.world().apps[0].widgets[1].shy = true;
    assert!(!click(&desk).contains(OTHER) && desk.record() == ["used"]);
    desk.fake.world().coming.push(Does::Say(2, "Invoice June".into()));
    let text = click(&desk);
    assert!(text.contains(OTHER) && desk.record() == ["used"], "{text}");
}
