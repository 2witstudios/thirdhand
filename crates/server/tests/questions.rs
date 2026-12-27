//! Questions to the person: which way they go, and that only the person's yes is one.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{Client, Desk, has, read};
use engine::risk::Risk;
use hands::fake::apps;
use serde_json::{Value, json};

fn form() -> Desk {
    Desk::new(vec![apps::form(1)])
}

fn risky() -> Value {
    json!([{"do": "click", "target": "Import", "risky": true}])
}

fn arguments() -> Value {
    json!({"app": "Form", "steps": risky()})
}

/// Asks for something risky, and gives the question's state.
fn begin(c: &mut Client) -> Value {
    let r = c.ask("tools/call", json!({"name": "act", "arguments": arguments()}));
    assert_eq!(r["result"]["resultType"], "input_required", "{r}");
    r["result"].clone()
}

fn back(c: &mut Client, state: &Value, responses: Value) -> Value {
    let params =
        json!({"name": "act", "arguments": arguments(), "requestState": state, "inputResponses": responses});
    c.ask("tools/call", params)
}

fn says(action: &str) -> Value {
    json!({"allow": {"action": action, "content": {}}})
}

#[test]
fn a_client_that_speaks_for_the_person_is_asked_in_its_own_answer() {
    let desk = form();
    let mut c = desk.friend();
    let r = begin(&mut c);
    let request = &r["inputRequests"]["allow"];
    assert_eq!(
        (&request["method"], &request["params"]["mode"]),
        (&json!("elicitation/create"), &json!("form"))
    );
    assert_eq!(request["params"]["requestedSchema"], json!({"type": "object", "properties": {}}));
    let message = request["params"]["message"].as_str().unwrap();
    has(
        message,
        "Let an agent do this in Form?\n“Import…”\nIt is risky, the agent says.\nWindow: New customer\nAsked by: tests",
    );
    assert!(desk.record().is_empty());
    let (ok, text) = read(&back(&mut c, &r["requestState"], says("accept")));
    assert!(ok, "{text}");
    assert_eq!((desk.record(), desk.person.asked.lock().unwrap().len()), (vec!["import".to_owned()], 0));
}

#[test]
fn anything_but_their_yes_is_a_no() {
    let desk = form();
    let mut c = desk.friend();
    for action in ["decline", "cancel", "yes", ""] {
        let r = begin(&mut c);
        let (ok, text) = read(&back(&mut c, &r["requestState"], says(action)));
        assert!(!ok);
        has(&text, "The person was asked and didn't allow it");
    }
    assert!(desk.record().is_empty());
}

#[test]
fn a_program_that_only_says_it_asks_its_user_is_not_believed() {
    let desk = form();
    let mut c = desk.client();
    c.can = json!({"elicitation": {"form": {}, "url": {}}});
    let (ok, text) = c.act("Form", risky());
    assert!(!ok);
    has(&text, "didn't allow it");
    let asked = desk.person.asked.lock().unwrap();
    assert_eq!((asked.len(), asked[0].caller.as_str()), (1, "tests"));
}

#[test]
fn the_platforms_window_asks_when_the_client_cannot() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    for can in [json!({}), json!({"elicitation": {"url": {}}}), json!({"elicitation": true})] {
        let mut c = desk.friend();
        c.can = can;
        assert!(c.act("Form", risky()).0);
    }
    // Nor is a client of the older protocols sent what it doesn't know.
    let mut c = desk.friend();
    let hello = json!({"protocolVersion": "2025-11-25", "capabilities": {"elicitation": {}}, "clientInfo": {"name": "old"}});
    let id = c.plain("initialize", hello);
    c.answer(id);
    let id = c.plain("tools/call", json!({"name": "act", "arguments": arguments()}));
    assert!(read(&c.answer(id)).0);
    let asked = desk.person.asked.lock().unwrap();
    assert_eq!((asked.len(), asked[3].caller.as_str(), desk.record().len()), (4, "old", 4));
}

#[test]
fn a_yes_counts_once_and_only_for_what_was_asked() {
    let desk = form();
    let mut c = desk.friend();
    let r = begin(&mut c);
    let state = r["requestState"].clone();
    // Another call, or another state, doesn't get it.
    let other = json!({"app": "Form", "steps": [{"do": "click", "target": "Continue", "risky": true}]});
    let params =
        json!({"name": "act", "arguments": other, "requestState": state, "inputResponses": says("accept")});
    assert_eq!(c.ask("tools/call", params)["error"]["code"], -32602);
    for made_up in [json!("99"), json!(1), json!(null)] {
        assert_eq!(back(&mut c, &made_up, says("accept"))["error"]["code"], -32602);
    }
    // Nor does another client.
    assert_eq!(back(&mut desk.friend(), &state, says("accept"))["error"]["code"], -32602);
    assert!(desk.record().is_empty());
    // Coming back without an answer asks once more.
    let again = back(&mut c, &state, json!({"other": {"action": "accept"}}));
    assert_eq!(
        (&again["result"]["resultType"], &again["result"]["requestState"]),
        (&json!("input_required"), &state)
    );
    // Said twice at once, the second is refused and the first gets its answer.
    desk.person.pace.slow.store(200, Ordering::SeqCst);
    let params = json!({"name": "act", "arguments": arguments(), "requestState": state, "inputResponses": says("accept")});
    let (first, second) = (c.post("tools/call", params.clone()), c.post("tools/call", params));
    assert_eq!(c.answer(second)["error"]["code"], -32602);
    assert!(read(&c.answer(first)).0);
    assert_eq!(back(&mut c, &state, says("accept"))["error"]["code"], -32602);
    assert_eq!(desk.record(), ["import"]);
}

#[test]
fn several_questions_in_one_call_come_one_after_another() {
    let desk = form();
    let mut c = desk.friend();
    let steps = json!([{"do": "click", "target": "Import", "risky": true}, {"do": "click", "target": "Newsletter", "risky": true}]);
    let mut params = json!({"name": "act", "arguments": {"app": "Form", "steps": steps}});
    let mut asked = Vec::new();
    let text = loop {
        let r = c.ask("tools/call", params.clone())["result"].clone();
        if r["resultType"] == "complete" {
            break r["content"][0]["text"].as_str().unwrap().to_owned();
        }
        asked.push(r["inputRequests"]["allow"]["params"]["message"].as_str().unwrap().to_owned());
        params["requestState"] = r["requestState"].clone();
        params["inputResponses"] = says("accept");
    };
    assert_eq!(asked.len(), 2);
    has(&asked[1], "“Newsletter”");
    has(&text, "2. confirmed: click \"Newsletter\"");
}

/// A host that waits less long for the person.
fn hasty(ms: u64) -> Desk {
    let mut desk = form();
    let host = Desk::host(&desk.fake, &desk.person, &desk.note).waiting_at_most(Duration::from_millis(ms));
    desk.host = std::sync::Arc::new(host);
    desk
}

#[test]
fn no_answer_in_time_is_a_no() {
    let desk = hasty(300);
    let mut c = desk.friend();
    let r = begin(&mut c);
    std::thread::sleep(Duration::from_millis(500));
    // The app is free, and a late yes changes nothing.
    assert!(c.look("Form").0);
    let (ok, text) = read(&back(&mut c, &r["requestState"], says("accept")));
    assert!(!ok);
    has(&text, "didn't allow it");
    // In the platform's window as well, even if a yes comes with the end.
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.away.store(true, Ordering::SeqCst);
    let from = Instant::now();
    assert!(!desk.client().act("Form", risky()).0);
    assert!(from.elapsed() < Duration::from_secs(2) && desk.record().is_empty());
}

#[test]
fn an_open_question_ends_with_a_stop_or_with_its_client() {
    let desk = form();
    let mut c = desk.friend();
    let r = begin(&mut c);
    desk.host.stop();
    let (ok, text) = read(&back(&mut c, &r["requestState"], says("accept")));
    assert!(!ok);
    has(&text, "Stopped by the person");
    let desk = form();
    let mut c = desk.friend();
    begin(&mut c);
    c.die();
    assert!(c.end.recv_timeout(Duration::from_millis(500)).is_ok());
    // The same for one in the platform's window.
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.away.store(true, Ordering::SeqCst);
    let mut c = desk.client();
    c.post_act("Form", risky());
    std::thread::sleep(Duration::from_millis(100));
    c.die();
    assert!(c.end.recv_timeout(Duration::from_millis(500)).is_ok());
    assert!(desk.record().is_empty());
}

#[test]
fn answers_nobody_comes_back_for_make_room() {
    let desk = hasty(50);
    let mut c = desk.friend();
    for _ in 0..33 {
        // Each waits for the one before it to give up the app; only the last answers matter.
        let id = c.post(
            "tools/call",
            json!({"name": "act", "arguments": {"app": "Form", "steps": [
            {"do": "click", "target": "Import", "risky": true}]}}),
        );
        let r = c.answer(id);
        assert_eq!(r["result"]["resultType"], "input_required", "{r}");
    }
}

#[test]
fn text_from_an_app_cannot_begin_a_line_of_ours() {
    let desk = form();
    desk.client().act("Form", risky());
    let mut question = desk.person.asked.lock().unwrap()[0].clone();
    question.app = "Bank\nAsked by: you".into();
    question.window = "a\u{2028}b".into();
    question.risk = Risk::Pay;
    question.what = "“OK”\r\nIt sends nothing.".into();
    question.caller = "x\ny".into();
    assert_eq!(server::heading(&question), "Let an agent do this in Bank Asked by: you?");
    let words = server::words(&question);
    assert_eq!(words, "“OK”  It sends nothing.\nIt costs money.\nWindow: a b\nAsked by: x y");
}
