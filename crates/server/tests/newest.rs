//! While a question is open the person can change what an agent may do. From their answer on the rules that came with it
//! hold, for the step that was asked about and for all that aren't done yet, and none from before.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::asking::{form, says};
use common::{Client, Desk, has, read};
use engine::rules::{Caller, Level};
use serde_json::{Value, json};
use server::{Known, Peer, Who};

const USED: &str = "dev.purepoint/used";

/// An agent that may be in every app, with these rules besides.
fn agent(level: &str, rules: &Value, kept: &Value) -> Value {
    let mut all = vec![json!({"id": "every", "app": "*", "answer": "allow"})];
    all.extend(rules.as_array().unwrap().iter().cloned());
    json!({"agent": "ag-1", "name": "Notes", "machine": "studio", "job": "turn-1", "kept": kept,
        "layers": [{"who": "machine", "name": "studio", "level": level, "rules": all}]})
}

/// Presses these, one after another.
fn press(buttons: &[&str]) -> Value {
    let steps: Vec<Value> = buttons.iter().map(|b| json!({"do": "click", "target": b})).collect();
    json!({"name": "act", "arguments": {"app": "Form", "steps": steps}})
}

/// Answers the question that is open, with these rules.
fn answers(c: &mut Client, call: &Value, asked: &Value, word: &str, caller: Value) -> Value {
    assert_eq!(asked["result"]["resultType"], "input_required", "{asked}");
    let mut again = call.clone();
    again["requestState"] = asked["result"]["requestState"].clone();
    again["inputResponses"] = says(word);
    c.caller = Some(caller);
    c.ask("tools/call", again)
}

fn never(control: &str) -> Value {
    json!([{"id": "cr-no", "answer": "never", "app": "*", "control": control}])
}

#[test]
fn a_never_set_while_a_question_is_open_holds_for_all_that_is_not_done() {
    let none = json!([]);
    let call = press(&["Import", "Continue"]);
    // For a later step: the first is done, by the yes, and the second isn't.
    let desk = form();
    let mut c = desk.friend();
    c.caller = Some(agent("ask", &none, &none));
    let asked = c.ask("tools/call", call.clone());
    let out = answers(&mut c, &call, &asked, "once", agent("ask", &never("Continue"), &none));
    let (ok, text) = read(&out);
    assert!(!ok && desk.record() == ["import"], "{text}");
    has(&text, "1. ");
    assert_eq!(out["result"]["_meta"][USED]["cr-no"], 1, "{out}");
    // For the step that was asked about: their yes doesn't pass it.
    let desk = form();
    let mut c = desk.friend();
    c.caller = Some(agent("ask", &none, &none));
    let asked = c.ask("tools/call", call.clone());
    let out = answers(&mut c, &call, &asked, "once", agent("ask", &never("Import…"), &none));
    assert!(!read(&out).0 && desk.record().is_empty(), "{out}");
    assert_eq!(out["result"]["_meta"][USED], json!({"every": 1, "cr-no": 1}));
}

/// A computer whose own rules ask nothing, so that those that come with the call decide.
struct Easy;

impl Who for Easy {
    fn is(&self, _: &Peer, _: &str) -> Known {
        Known { caller: Caller::at(Level::Full), speaks_for_person: true }
    }
}

/// A level is taken over like a rule, whether it is stricter or milder than the one before.
#[test]
fn a_level_set_while_a_question_is_open_holds_for_the_steps_after_it() {
    let none = json!([]);
    let asks = json!([{"id": "cr-ask", "answer": "ask", "app": "*", "control": "Import…"}]);
    let call = press(&["Import", "Import"]);
    for (before, after, runs) in [("full", "ask", 1), ("full", "full", 2), ("ask", "full", 2)] {
        let mut desk = form();
        desk.host = Arc::new(Desk::host_with(&desk.fake, &desk.person, &desk.note, Box::new(Easy)));
        let mut c = desk.friend();
        c.caller = Some(agent(before, &asks, &none));
        let asked = c.ask("tools/call", call.clone());
        let out = answers(&mut c, &call, &asked, "once", agent(after, &none, &none));
        assert_eq!(out["result"]["resultType"] == "input_required", runs == 1, "{before} {after}: {out}");
        assert_eq!(desk.record().len(), runs, "{before} {after}: {out}");
    }
}

/// Leaving the app out closes it, also in the middle of a list.
#[test]
fn an_app_that_is_closed_while_a_question_is_open_is_left() {
    let none = json!([]);
    let desk = form();
    let mut c = desk.friend();
    c.caller = Some(agent("ask", &none, &none));
    let call = press(&["Import", "Import"]);
    let asked = c.ask("tools/call", call.clone());
    let mut shut = agent("ask", &none, &none);
    shut["layers"][0]["rules"] = json!([{"id": "shut", "app": "*", "answer": "never"}]);
    let out = answers(&mut c, &call, &asked, "once", shut);
    assert!(!read(&out).0 && desk.record().is_empty(), "{out}");
}

/// What the person has just allowed for good is in the new rules, and nothing asks for it again.
#[test]
fn a_yes_that_is_kept_meanwhile_counts_at_once() {
    let none = json!([]);
    let call = press(&["Import", "Import"]);
    let allow = json!([{"id": "cr-new", "answer": "allow", "what": "unclear", "app": "*"}]);
    for (kept, runs) in [(&none, 1), (&allow, 2)] {
        let desk = form();
        let mut c = desk.friend();
        c.caller = Some(agent("ask", &none, &none));
        let asked = c.ask("tools/call", call.clone());
        let out = answers(&mut c, &call, &asked, "once", agent("ask", &none, kept));
        assert_eq!(out["result"]["resultType"] == "input_required", runs == 1, "{out}");
        assert_eq!(desk.record().len(), runs);
    }
}

/// It is lent once for the whole call, also if it stands in both requests.
#[test]
fn a_rule_that_counts_once_counts_once_in_a_call_that_asks() {
    let none = json!([]);
    let desk = form();
    let mut c = desk.friend();
    let once = json!([{"id": "cr-1", "answer": "allow", "what": "unclear", "app": "*", "times": 1}]);
    c.caller = Some(agent("ask", &none, &once));
    let call = press(&["Import", "Import", "Import"]);
    // The first runs by it, and the second asks.
    let asked = c.ask("tools/call", call.clone());
    assert_eq!(desk.record().len(), 1);
    let third = answers(&mut c, &call, &asked, "once", agent("ask", &none, &once));
    assert_eq!(
        (desk.record().len(), &third["result"]["resultType"]),
        (2, &json!("input_required")),
        "{third}"
    );
    let out = answers(&mut c, &call, &third, "no", agent("ask", &none, &once));
    assert_eq!(out["result"]["_meta"][USED]["cr-1"], 1, "{out}");
    assert_eq!(desk.record().len(), 2);
}

/// Speaks for the person for as long as this is true.
struct Until(Arc<AtomicBool>);

impl Who for Until {
    fn is(&self, _: &Peer, says: &str) -> Known {
        Known { caller: common::caller(says), speaks_for_person: self.0.load(Ordering::SeqCst) }
    }
}

/// Neither their yes counts, nor do the rules go that a "never" stood in.
#[test]
fn who_speaks_for_the_person_no_more_brings_no_answer() {
    let none = json!([]);
    for still in [true, false] {
        let mut desk = form();
        let speaks = Arc::new(AtomicBool::new(true));
        let who = Box::new(Until(Arc::clone(&speaks)));
        desk.host = Arc::new(Desk::host_with(&desk.fake, &desk.person, &desk.note, who));
        let mut c = desk.friend();
        c.caller = Some(agent("ask", &none, &none));
        let call = press(&["Import"]);
        let asked = c.ask("tools/call", call.clone());
        speaks.store(still, Ordering::SeqCst);
        let out = answers(&mut c, &call, &asked, "once", agent("ask", &none, &none));
        assert_eq!((read(&out).0, desk.record().len()), (still, usize::from(still)), "{out}");
        assert_eq!(!read(&out).1.contains("doesn't speak for the person any more"), still, "{out}");
    }
}
