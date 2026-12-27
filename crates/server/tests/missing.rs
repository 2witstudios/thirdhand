//! An app that the system doesn't let us use yet: what is asked for, when, and what the agent hears.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::BufReader;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use common::{Client, Desk, has, read};
use engine::rules::Level;
use hands::fake::apps;
use serde_json::{Value, json};
use server::link::{self, Want};

/// Nothing is allowed yet.
fn locked() -> Desk {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.person.forbids.store(true, SeqCst);
    desk
}

fn click() -> Value {
    json!([{"do": "click", "target": "Import"}])
}

fn named(run: u64, name: &str) -> hands::fake::FakeApp {
    let mut other = apps::form(run);
    (other.app.name, other.app.key) = (name.into(), format!("test.{name}"));
    other
}

/// For how many apps it was asked for, and nothing else was asked or done.
fn lacked(desk: &Desk) -> usize {
    assert!(desk.record().is_empty() && desk.person.asked.lock().unwrap().is_empty());
    desk.person.lacked.lock().unwrap().len()
}

fn until(there: impl Fn() -> bool) {
    for _ in 0..1000 {
        if there() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("it never came");
}

/// An `act` that waits for the person.
fn waiting() -> (Desk, Client, u64) {
    let desk = locked();
    desk.person.away.store(true, SeqCst);
    let mut c = desk.client();
    let id = c.post_act("Form", click());
    until(|| lacked(&desk) == 1);
    (desk, c, id)
}

#[test]
fn nothing_is_tried_without_it_and_each_call_looks_again() {
    let desk = locked();
    let mut c = desk.client();
    for forbids in [true, false, true] {
        desk.person.forbids.store(forbids, SeqCst);
        let (ok, text) = c.look("Form");
        assert_eq!((ok, text == "The person has to allow it."), (!forbids, forbids), "{text}");
    }
    assert!(!c.act("Form", click()).0);
    assert_eq!(lacked(&desk), 3);
}

#[test]
fn the_call_goes_on_once_the_person_has_allowed_it() {
    let (desk, mut c, id) = waiting();
    // The step itself is asked about too.
    desk.person.yes.store(true, SeqCst);
    desk.person.forbids.store(false, SeqCst);
    desk.person.away.store(false, SeqCst);
    let (_, text) = read(&c.answer(id));
    assert!(!text.contains("has to allow it"), "{text}");
    until(|| desk.record().len() == 1);
}

/// The person takes their time, and another agent has work elsewhere.
#[test]
fn whoever_uses_another_app_isnt_held_up() {
    let desk = Desk::new(vec![apps::form(1), named(2, "Other")]);
    desk.person.forbids.store(true, SeqCst);
    desk.person.away.store(true, SeqCst);
    let mut waits = desk.client();
    let id = waits.post_act("Form", click());
    until(|| lacked(&desk) == 1);
    assert!(desk.fake.world().front == Some(99), "the person has their app in front");
    // Only the first one is locked.
    desk.person.only.store(true, SeqCst);
    let (ok, text) = desk.client().look("Other");
    assert!(ok, "{text}");
    desk.person.away.store(false, SeqCst);
    has(&read(&waits.answer(id)).1, "has to allow it");
}

/// Minutes may have passed since they were asked.
#[test]
fn the_app_and_the_rules_are_looked_at_again_once_it_is_allowed() {
    for ended in [true, false] {
        let (desk, mut c, id) = waiting();
        if ended {
            desk.fake.world().apps[0].app.running = false;
        } else {
            // It isn't one any more that agents may use at all.
            desk.fake.world().apps[0].app.kind = hands::Kind::OffLimits;
        }
        desk.person.yes.store(true, SeqCst);
        desk.person.forbids.store(false, SeqCst);
        desk.person.away.store(false, SeqCst);
        let (ok, text) = read(&c.answer(id));
        assert!(!ok);
        has(&text, if ended { "isn't running" } else { "off limits" });
        assert!(desk.record().is_empty());
    }
}

#[test]
fn a_stop_ends_the_wait_and_so_does_an_agent_that_goes() {
    let (desk, mut c, id) = waiting();
    // Allowed or not, a stop counts.
    desk.person.forbids.store(false, SeqCst);
    desk.host.stop();
    has(&read(&c.answer(id)).1, "Stopped by the person");
    assert!(desk.record().is_empty());

    let (_desk, mut c, _) = waiting();
    c.die();
    assert!(c.end.recv_timeout(Duration::from_secs(2)).is_ok());
}

/// Else an agent could bring up a window about an app that it may not use anyway.
#[test]
fn an_app_that_the_rules_forbid_is_never_asked_for() {
    let desk = locked();
    let mut c = desk.friend();
    let caller = |level: &str, answer: &str| {
        let rule = json!({"id": "every", "app": "*", "answer": answer});
        let layer = json!({"who": "machine", "name": "tests", "level": level, "rules": [rule]});
        Some(json!({"name": "tests", "layers": [layer]}))
    };
    for (level, answer) in [("ask", "never"), ("full", "never"), ("off", "allow")] {
        c.caller = caller(level, answer);
        assert!(!c.look("Form").0, "{level} {answer}");
        assert_eq!(lacked(&desk), 0, "{level} {answer}");
    }
    c.caller = caller("full", "allow");
    assert!(!c.look("Form").0);
    // The strictest counts, and this computer's own say Ask.
    assert_eq!(*desk.person.lacked.lock().unwrap(), [("Form".to_owned(), Level::Ask)]);
}

#[test]
fn the_list_of_apps_needs_none() {
    let desk = locked();
    let mut c = desk.client();
    let (ok, text) = read(&c.ask("tools/call", json!({"name": "look", "arguments": {}})));
    assert!(ok && text.contains("Form"), "{text}");
    assert_eq!(lacked(&desk), 0);
}

#[test]
fn an_app_that_doesnt_run_isnt_started_without_it() {
    let desk = locked();
    desk.fake.world().apps[0].app.running = false;
    assert!(!desk.client().look("Form").0);
    assert_eq!(lacked(&desk), 1);
}

#[test]
fn an_update_doesnt_come_between() {
    let (desk, c, _) = waiting();
    let host = Arc::clone(&desk.host);
    let (from, mut to, _) = desk.connect(None);
    let asks = std::thread::spawn(move || link::ask(Want::Leave, &mut BufReader::new(from), &mut to));
    std::thread::sleep(Duration::from_millis(100));
    assert!(!asks.is_finished(), "a call that waits for the person is under way");
    host.stop();
    assert_eq!(asks.join().unwrap(), Ok("nothing is being done".into()));
    drop(c);
}

#[test]
fn status_says_it_below_the_first_line() {
    let desk = locked();
    let status = || {
        let (from, mut to, _) = desk.connect(None);
        link::ask(Want::Status, &mut BufReader::new(from), &mut to)
    };
    assert_eq!(status(), Ok("ready\nIt may use no app.".into()));
    desk.person.forbids.store(false, SeqCst);
    assert_eq!(status(), Ok("ready".into()));
}
