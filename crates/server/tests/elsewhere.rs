//! A question that comes up in thirdhand's own window is told to the client at once, and why it isn't in its chat; and
//! what the rules count for of a client that isn't trusted.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::asking::{form, says};
use common::{Client, Desk, LONG, caller, has, read};
use serde_json::{Value, json};
use server::{Known, Peer, Strangers, Who};

const STRANGER: &str = "thirdhand can't tell that this program speaks for you";
const USED: &str = "dev.purepoint/used";

fn risky(targets: &[&str]) -> Value {
    let steps: Vec<Value> =
        targets.iter().map(|t| json!({"do": "click", "target": t, "risky": true})).collect();
    json!({"name": "act", "arguments": {"app": "Form", "steps": steps}})
}

/// Asks for this and wants news of it by this token.
fn post(c: &mut Client, params: Value, token: &Value) -> u64 {
    let (id, line) = c.message("tools/call", params);
    let mut whole: Value = serde_json::from_str(&line).unwrap();
    whole["params"]["_meta"]["progressToken"] = token.clone();
    c.raw(&whole.to_string());
    id
}

fn note(token: &Value, count: u64, why: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {
        "progressToken": token, "progress": count,
        "message": format!("thirdhand asks in its own window on this computer, for 60 seconds: {why}"),
        "_meta": {"dev.purepoint/asks-in-its-window": {"why": why, "seconds": 60}}}})
}

/// A client that says it can ask the person, which nobody vouches for.
fn stranger(desk: &Desk) -> Client {
    let mut c = desk.client();
    c.can = desk.friend().can;
    c
}

/// The person may be far from the window, so that it is there can't wait until it is over.
#[test]
fn a_client_hears_of_the_window_while_it_is_open() {
    let desk = form();
    desk.person.away.store(true, Ordering::SeqCst);
    let mut c = stranger(&desk);
    let token = json!("turn-1/3");
    let id = post(&mut c, risky(&["Import"]), &token);
    assert_eq!(c.any(LONG).unwrap(), note(&token, 1, STRANGER));
    // Nothing more until the person has answered.
    assert_eq!(c.any(Duration::from_millis(200)), None);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.away.store(false, Ordering::SeqCst);
    let out = c.any(LONG).unwrap();
    assert!(out["id"] == id && read(&out).0, "{out}");
}

#[test]
fn each_window_of_a_call_is_told_and_counted() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    let mut c = stranger(&desk);
    post(&mut c, risky(&["Import", "Import"]), &json!(7));
    let asked = || desk.person.asked.lock().unwrap().len();
    for count in [1, 2] {
        assert_eq!(c.any(LONG).unwrap(), note(&json!(7), count, STRANGER));
    }
    assert!(read(&c.any(LONG).unwrap()).0);
    assert_eq!(asked(), 2);
    // A call that asks nothing has no news.
    let id = post(&mut c, json!({"name": "look", "arguments": {"app": "Form"}}), &json!(8));
    assert_eq!((c.any(LONG).unwrap()["id"].clone(), asked()), (json!(id), 2));
}

#[test]
fn only_a_client_that_wants_it_is_told() {
    let desk = form();
    let can = desk.friend().can;
    let odd = [json!(null), json!(true), json!({"a": 1}), json!([1])];
    for (can, token) in odd.into_iter().map(|t| (can.clone(), t)).chain([(json!({}), json!("t"))]) {
        let mut c = desk.client();
        c.can = can;
        let id = post(&mut c, risky(&["Import"]), &token);
        assert_eq!(c.any(LONG).unwrap()["id"], id, "{token}");
    }
    assert_eq!(desk.person.asked.lock().unwrap().len(), 5);
}

#[test]
fn a_client_that_is_trusted_hears_only_of_what_its_chat_cannot_show() {
    let desk = form();
    let long = "Continue ".repeat(40).trim_end().to_owned();
    let at = desk.fake.world().apps[0].widgets.iter().position(|w| w.control.label == "Continue").unwrap();
    desk.fake.world().apps[0].widgets[at].control.label.clone_from(&long);
    let steps = risky(&["Import", &long]);
    let mut c = desk.friend();
    post(&mut c, steps.clone(), &json!("first"));
    let asked = c.any(LONG).unwrap()["result"].clone();
    assert_eq!(asked["resultType"], "input_required", "{asked}");
    // The call goes on under a new request, and that is the one that waits.
    let mut again = steps;
    again["requestState"] = asked["requestState"].clone();
    again["inputResponses"] = says("once");
    let id = post(&mut c, again, &json!("second"));
    assert_eq!(c.any(LONG).unwrap(), note(&json!("second"), 1, "the question is too long for a chat"));
    assert_eq!(c.any(LONG).unwrap()["id"], id);
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
}

/// Knows why nobody is trusted yet, and notes whom it was asked about.
struct Waits(Arc<Mutex<Vec<Option<u32>>>>);

impl Who for Waits {
    fn is(&self, _: &Peer, says: &str) -> Known {
        Known { caller: caller(says), speaks_for_person: false }
    }
    fn why(&self, peer: &Peer) -> String {
        self.0.lock().unwrap().push(peer.process);
        "it wasn't introduced yet".to_owned()
    }
}

#[test]
fn why_is_what_is_known_of_the_process_that_asks() {
    let (mut desk, about) = (form(), Arc::default());
    let who = Box::new(Waits(Arc::clone(&about)));
    desk.host = Arc::new(Desk::host_with(&desk.fake, &desk.person, &desk.note, who));
    let mut c = desk.friend();
    post(&mut c, risky(&["Import"]), &json!(1));
    assert_eq!(c.any(LONG).unwrap(), note(&json!(1), 1, "it wasn't introduced yet"));
    assert_eq!(*about.lock().unwrap(), [Some(common::FRIEND)]);
    assert_eq!(Strangers.why(&Peer { process: Some(common::FRIEND), token: None }), STRANGER);
}

fn rules(level: &str, rules: &Value, kept: &Value) -> Value {
    json!({"agent": "ag-1", "name": "Notes", "machine": "studio", "job": "turn-1", "kept": kept,
        "layers": [{"who": "machine", "name": "studio", "level": level, "rules": rules}]})
}

#[test]
fn a_stranger_can_only_make_the_rules_stricter() {
    let none = json!([]);
    let never = json!([{"id": "no", "app": "*", "answer": "never"}]);
    let all = json!([{"id": "in", "app": "*", "answer": "allow"}, {"id": "any", "what": "unclear", "app": "*", "answer": "allow"}]);
    let import = || json!({"name": "act", "arguments": {"app": "Form", "steps": [{"do": "click", "target": "Import"}]}});
    // How often the window asks, and whether their yes there gets it done.
    for (what, sent, asked, done) in [
        ("nothing", None, 1, true),
        ("their never", Some(rules("full", &never, &none)), 0, false),
        ("their allow", Some(rules("full", &all, &none)), 1, true),
        ("their always", Some(rules("full", &all, &all)), 1, true),
        ("half a rule", Some(rules("full", &json!([{"id": "a"}]), &none)), 0, false),
        ("no layers", Some(json!({"name": "Notes", "layers": []})), 0, false),
    ] {
        let desk = form();
        desk.person.yes.store(true, Ordering::SeqCst);
        let mut c = desk.client();
        c.caller = sent;
        let out = c.ask("tools/call", import());
        let count = desk.person.asked.lock().unwrap().len();
        assert_eq!((count, desk.record().len()), (asked, usize::from(done)), "{what}: {out}");
        assert_eq!(read(&out).0, done, "{what}: {out}");
        let used = &out["result"]["_meta"][USED];
        assert_eq!(used["no"] == 1, what == "their never", "{out}");
        assert_eq!(used.is_null(), !["their never", "their allow", "their always"].contains(&what), "{out}");
    }
}

/// Reading an app that this computer lets everyone read.
#[test]
fn what_a_stranger_asks_the_person_about_is_asked() {
    let desk = form();
    let mut c = desk.client();
    let look = || json!({"name": "look", "arguments": {"app": "Form"}});
    assert!(read(&c.ask("tools/call", look())).0 && desk.person.asked.lock().unwrap().is_empty());
    c.caller = Some(rules("ask", &json!([]), &json!([])));
    let (ok, text) = read(&c.ask("tools/call", look()));
    assert!(!ok, "{text}");
    has(&text, "didn't allow it");
    assert_eq!(desk.person.asked.lock().unwrap()[0].caller, "tests");
}
