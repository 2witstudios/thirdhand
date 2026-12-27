//! The rules that come with a call: from whom they are taken, what a question offers, and what goes back.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::asking::{NO, form, says};
use common::{Client, has, read};
use serde_json::{Value, json};

const USED: &str = "dev.purepoint/used";

/// An agent with one layer, as PurePoint says it.
fn agent(level: &str, rules: &Value, kept: &Value) -> Value {
    json!({"agent": "ag-1", "name": "Notes", "machine": "studio", "job": "turn-1", "kept": kept,
        "layers": [{"who": "machine", "name": "studio", "level": level, "rules": rules}]})
}

fn import() -> Value {
    json!({"name": "act", "arguments": {"app": "Form", "steps": [{"do": "click", "target": "Import"}]}})
}

/// Gives this word to the question that is open.
fn answer(c: &mut Client, asked: &Value, word: &str) -> Value {
    let mut again = import();
    again["requestState"] = asked["requestState"].clone();
    again["inputResponses"] = says("once");
    again["inputResponses"]["allow"]["content"]["allow"] = json!(word);
    c.ask("tools/call", again)
}

fn asked(result: &Value) -> (&Value, &Value, &Value) {
    assert_eq!(result["resultType"], "input_required", "{result}");
    let params = &result["inputRequests"]["allow"]["params"];
    let words = &params["requestedSchema"]["properties"]["allow"]["enum"];
    (&params["message"], words, &params["_meta"]["dev.purepoint/person-only"]["rule"])
}

#[test]
fn an_always_makes_a_rule_that_lets_the_next_call_through() {
    let desk = form();
    let mut c = desk.friend();
    c.caller = Some(agent("ask", &json!([]), &json!([])));
    // First for being in the app, which the chat puts in its own words.
    let first = c.ask("tools/call", import())["result"].clone();
    let (message, words, place) = asked(&first);
    let id = place["app"].clone();
    assert_eq!((message, words), (&json!(""), &json!(["once", "job", "always"])));
    assert_eq!(*place, json!({"app": id, "app_name": "Form"}));
    // Then for the step, with all that stands around the button.
    let second = answer(&mut c, &first, "always")["result"].clone();
    let (message, words, button) = asked(&second);
    has(message.as_str().unwrap(), "“Import…”");
    assert_eq!(*words, json!(["once", "job", "always"]));
    assert_eq!((&button["what"], &button["control"]), (&json!("unclear"), &json!("Import…")));
    has(button["exactly"].as_str().unwrap(), "Newsletter");
    assert!(desk.record().is_empty());
    let done = answer(&mut c, &second, "always");
    assert!(read(&done).0, "{done}");
    // The client keeps both and sends them along.
    let keep = |rule: &Value, id: &str| {
        let mut rule = rule.clone();
        rule.as_object_mut().unwrap().remove("app_name");
        (rule["id"], rule["answer"]) = (json!(id), json!("allow"));
        rule
    };
    let mut kept = json!([keep(place, "cr-place"), keep(button, "cr-button")]);
    kept[1]["times"] = json!(1);
    let mut next = desk.friend();
    next.caller = Some(agent("ask", &json!([]), &kept));
    let out = next.ask("tools/call", import());
    assert!(read(&out).0, "{out}");
    assert_eq!(out["result"]["_meta"][USED]["cr-button"], 1);
    assert_eq!(desk.record().len(), 2);
    assert!(desk.person.asked.lock().unwrap().is_empty());
}

#[test]
fn a_never_that_comes_along_holds_and_goes_back_by_name() {
    let desk = form();
    let mut c = desk.friend();
    let never = json!([{"id": "cr-no", "answer": "never", "what": "unclear"}]);
    c.caller = Some(agent("full", &never, &json!([])));
    let out = c.ask("tools/call", import());
    assert!(!read(&out).0 && desk.record().is_empty(), "{out}");
    assert_eq!(out["result"]["_meta"][USED], json!({"cr-no": 1}));
}

/// This computer has a say as well: what comes along never makes it less strict.
#[test]
fn this_computers_own_level_counts_too() {
    let desk = form();
    let mut c = desk.friend();
    c.caller = Some(agent("full", &json!([]), &json!([])));
    asked(&c.ask("tools/call", import())["result"]);
}

#[test]
fn rules_that_cannot_be_read_refuse_the_call() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    for bad in [
        json!(null),
        json!({}),
        agent("off", &json!([]), &json!([])),
        agent("full", &json!([{"id": "a", "answer": "never", "whit": "send"}]), &json!([])),
    ] {
        let mut c = desk.friend();
        c.caller = Some(bad);
        let (ok, text) = read(&c.ask("tools/call", import()));
        assert!(!ok);
        has(&text, "The rules for this agent can't be read, so nothing was done.");
    }
    assert!(desk.record().is_empty());
}

/// Any program can write rules for itself. Only from one that speaks for the person are they the person's.
#[test]
fn an_agent_gives_itself_no_rules() {
    let desk = form();
    let all = json!([{"id": "me", "answer": "allow", "what": "unclear", "app": "*"}]);
    let mut c = desk.client();
    c.can = desk.friend().can;
    c.caller = Some(agent("full", &all, &all));
    let out = c.ask("tools/call", import());
    has(&read(&out).1, NO);
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
    assert_eq!(out["result"]["_meta"].get(USED), None);
    assert!(desk.record().is_empty());
}

/// Whoever isn't known has no job that ends and nobody who keeps their rules. Their connection is the job.
#[test]
fn for_this_job_holds_as_long_as_the_connection() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.job.store(true, Ordering::SeqCst);
    let asked = || desk.person.asked.lock().unwrap().len();
    let mut c = desk.client();
    for _ in 0..3 {
        assert!(read(&c.ask("tools/call", import())).0);
    }
    assert_eq!(asked(), 1);
    assert!(read(&desk.client().ask("tools/call", import())).0);
    assert_eq!(asked(), 2);
    // Or until the person stops everything.
    desk.host.stop();
    assert!(!read(&c.ask("tools/call", import())).0);
    let mut line = desk.connect(None);
    std::io::Write::write_all(&mut line.1, b"{\"thirdhand\":1,\"want\":\"resume\"}\n").unwrap();
    let _ = line.2.recv_timeout(common::LONG).unwrap();
    assert!(read(&c.ask("tools/call", import())).0);
    assert_eq!(asked(), 3);
}

/// Without a job of its own nobody could say when a yes for it ends.
#[test]
fn for_this_job_takes_a_job() {
    let desk = form();
    let mut c = desk.friend();
    let mut agent = agent("ask", &json!([]), &json!([]));
    agent.as_object_mut().unwrap().remove("job");
    c.caller = Some(agent);
    let first = c.ask("tools/call", import())["result"].clone();
    assert_eq!(*asked(&first).1, json!(["once", "always"]));
}
