//! What goes back of the rules that came with a call: each that let something through, by where it came from, also if
//! the step broke off, and none that didn't.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::odd::Odd;
use common::{Desk, allows, confirmed, here};
use engine::rules::{Caller, From, Layer, Level, Rule, What, Where};
use engine::{Engine, Limits, Outcome};
use hands::fake::{Fake, FakeApp, apps, w};
use hands::{Action, Answer, Hands, Moment, Permit, Role, Trouble};
use serde_json::json;

const APP: &str = "test.app";

/// Allowed one time.
fn once(id: &str, what: What) -> Rule {
    Rule { times: Some(1), ..allows(id, Some(what), Where::AnyApp) }
}

fn form(kept: Vec<Rule>) -> Desk {
    let mut desk = Desk::new(vec![apps::form(1)]);
    desk.caller = Caller { kept, ..here() };
    desk
}

fn import(desk: &Desk, times: usize) -> Outcome {
    desk.act("Form", &vec![json!({"do": "click", "target": "Import"}); times].into())
}

/// The same id in another place is another rule: it isn't said to have counted, and doesn't use the first one up.
#[test]
fn a_rule_is_known_by_where_it_came_from() {
    let same = |answer| Rule { answer, ..allows("one", Some(What::Change), Where::AnyApp) };
    // One of this computer's own has the id of one that was kept and is about something else.
    let mut desk = form(vec![once("one", What::Publish)]);
    desk.caller.own = vec![Layer { name: String::new(), level: Level::Full, rules: Vec::new() }];
    desk.caller.own[0].rules = vec![same(engine::rules::Answer::Allow)];
    let types = json!([{"do": "type", "target": "Full name", "text": "Ana"}]);
    let out = desk.act("Form", &types);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    assert_eq!(out.used.keys().collect::<Vec<_>>(), ["here"], "{:?}", out.ruled);
    let own =
        |out: &Outcome| out.ruled.iter().flat_map(|r| &r.by).any(|b| b.id == "one" && b.from == From::Here);
    assert!(own(&out), "{:?}", out.ruled);
    // Nor is one that is lent spent by a layer's.
    let mut desk = form(vec![once("one", What::Unclear)]);
    desk.caller.layers[0].rules.push(same(engine::rules::Answer::Allow));
    let steps =
        json!([{"do": "type", "target": "Full name", "text": "Ana"}, {"do": "click", "target": "Import"}]);
    let out = desk.act("Form", &steps);
    assert_eq!(out.receipts.len(), 2);
    assert!(!out.text.contains("REFUSED"), "{}", out.text);
}

/// The person can write a rule for this computer that counts once. It comes in the first layer, and is used up like one
/// that is kept, by the next step at the latest.
#[test]
fn a_rule_of_this_computer_can_count_once() {
    let desk = |id: &str| {
        let mut desk = form(vec![once(id, What::Publish)]);
        desk.caller.layers[0].rules.push(once("pays", What::Unclear));
        desk
    };
    for other in ["another", "pays"] {
        let one = import(&desk(other), 1);
        assert_eq!((one.failed, one.used.get("pays")), (false, Some(&1)), "{}", one.text);
        let desk = desk(other);
        let two = import(&desk, 2);
        assert_eq!(desk.person.asked.lock().unwrap().len(), 1, "{}", two.text);
        assert_eq!(two.used.get("pays"), Some(&1));
    }
    // Nothing is said of it where it let nothing through.
    let out = desk("another").act("Form", &json!([{"do": "type", "target": "Full name", "text": "Ana"}]));
    assert_eq!(out.used.get("pays"), None);
}

/// A desktop that does this to every step but one that only brings an app forward.
fn instead(desk: &mut Desk, act: fn(&Fake, Permit, Moment) -> Result<Answer, Trouble>) {
    let act = Box::new(move |fake: &Fake, permit: Permit, until| {
        if *permit.action() == Action::Front { fake.act(permit, until) } else { act(fake, permit, until) }
    });
    let hands = Odd { act, ..Odd::new(&desk.fake) };
    desk.engine = Engine::new(Arc::new(hands), Limits::default());
}

/// A step that breaks off may have been done, and nobody can say. Where nothing was done for certain, nothing was used.
#[test]
fn what_was_lent_counts_where_a_step_broke_off() {
    let breaks = |fake: &Fake, permit, until| {
        let _ = fake.act(permit, until);
        panic!("as asked")
    };
    let mut desk = form(vec![once("once", What::Unclear)]);
    instead(&mut desk, breaks);
    let out = import(&desk, 1);
    assert!(out.failed && out.text.contains("may have done part of it"), "{}", out.text);
    assert_eq!((out.used.get("once"), out.used.get("here")), (Some(&1), Some(&1)), "{:?}", out.ruled);
    let mut desk = form(vec![once("once", What::Unclear)]);
    instead(&mut desk, |_, _, _| Err(Trouble::Gone));
    let out = import(&desk, 1);
    assert!(out.failed && !out.used.contains_key("once"), "{:?}", out.ruled);
}

/// In front it is two rules: one lets the app come, and one lets the step be done there.
#[test]
fn coming_forward_and_what_is_done_there_count_apart() {
    let shy = || {
        let mut app = FakeApp::new(1, "App", vec![w(Role::Window, "App"), w(Role::Button, "Zorp")]);
        app.app.key = APP.into();
        app.widgets[1].shy = true;
        let mut desk = Desk::new(vec![app]);
        let asks =
            |what| Rule { answer: engine::rules::Answer::Ask, ..allows("asks", Some(what), Where::AnyApp) };
        desk.caller =
            Caller { kept: vec![once("comes", What::Front), once("does", What::Unclear)], ..here() };
        desk.caller.layers[0].rules.push(asks(What::Front));
        desk.fake.pass(std::time::Duration::from_secs(5));
        desk
    };
    let zorp = json!([{"do": "click", "target": "Zorp"}]);
    let counts = |desk: &Desk| {
        let out = desk.act("App", &zorp);
        (out.used.get("comes").copied(), out.used.get("does").copied())
    };
    let desk = shy();
    assert_eq!(counts(&desk), (Some(1), Some(1)));
    assert_eq!(desk.fake.world().front, Some(99));
    // It came forward, and then there was nothing to use any more.
    let mut desk = shy();
    instead(&mut desk, |fake, permit, until| {
        if fake.world().front == Some(1) { Err(Trouble::Gone) } else { fake.act(permit, until) }
    });
    assert_eq!(counts(&desk), (Some(1), None));
    // It couldn't come forward at all.
    let act = Box::new(|fake: &Fake, permit: Permit, until| {
        if *permit.action() == Action::Front { Err(Trouble::Gone) } else { fake.act(permit, until) }
    });
    let mut desk = shy();
    desk.engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
    assert_eq!(counts(&desk), (None, None));
    let mut desk = shy();
    instead(&mut desk, |fake, permit, until| {
        assert_ne!(fake.world().front, Some(1), "as asked");
        fake.act(permit, until)
    });
    assert_eq!(counts(&desk), (Some(1), Some(1)));
    assert_eq!(desk.fake.world().front, Some(99));
}

/// An app that couldn't be started used nothing up either.
#[test]
fn an_app_that_did_not_start_used_nothing() {
    for (starts, times) in [(true, Some(1)), (false, None)] {
        let mut desk = form(vec![once("opens", What::Change)]);
        desk.caller.layers[0].rules.push(Rule {
            answer: engine::rules::Answer::Ask,
            ..allows("asks", Some(What::Change), Where::AnyApp)
        });
        desk.fake.world().apps[0].app.running = false;
        if !starts {
            instead(&mut desk, |_, _, _| Err(Trouble::Gone));
        }
        let out = desk.engine.look(&desk.call(), Some("Form"), None, None);
        assert_eq!((out.failed, out.used.get("opens").copied()), (!starts, times), "{:?}", out.ruled);
    }
}

/// A window that comes out of the Dock stays there, so whoever minimised it finds that in the receipt.
#[test]
fn a_window_that_was_put_back_for_the_front_is_told() {
    for (put_back, front) in [(true, true), (true, false), (false, true)] {
        let mut app = FakeApp::new(1, "App", vec![w(Role::Window, "App"), w(Role::Button, "Zorp")]);
        app.app.key = APP.into();
        app.widgets[1].shy = true;
        let mut desk = Desk::new(vec![app]);
        desk.caller = Caller::at(Level::Full);
        desk.fake.pass(std::time::Duration::from_secs(5));
        let act = Box::new(move |fake: &Fake, permit: Permit, until| {
            let front = *permit.action() == Action::Front;
            fake.act(permit, until).map(|told| if front && put_back { Answer::PutBack } else { told })
        });
        desk.engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
        // A step of its own, and one that works only there.
        let step = if front { json!([{"do": "front"}]) } else { json!([{"do": "click", "target": "Zorp"}]) };
        let out = desk.act("App", &step);
        assert!(!out.failed && !out.borrowed.is_empty(), "{}", out.text);
        assert_eq!(out.text.contains("so one of them was put back."), put_back, "{}", out.text);
    }
}
