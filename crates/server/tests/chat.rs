//! Questions in the agent's chat: who gets them there, what fits, and what an answer is good for.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::asking::{NO, NOTHING, arguments, back, begin, form, hasty, risky, says};
use common::{Client, LONG, has, read};
use serde_json::{Value, json};

#[test]
fn answers_an_agent_brings_along_get_it_nowhere() {
    let desk = form();
    let mut c = desk.friend();
    // Without a state the answer is to nothing: the person is asked.
    let params = json!({"name": "act", "arguments": arguments(), "inputResponses": says("once")});
    let r = c.ask("tools/call", params)["result"].clone();
    assert_eq!(r["resultType"], "input_required");
    assert!(desk.record().is_empty());
    // While that question is open, no state but its own is known.
    let real = r["requestState"].as_str().unwrap().to_owned();
    assert_eq!(real.len(), 32);
    for guess in ["", "0", "1", "2", &real[..31], &real.to_uppercase().replace(|c: char| c.is_numeric(), "0")]
    {
        assert_eq!(back(&mut c, &json!(guess), says("once"))["error"]["code"], -32602, "{guess}");
    }
    assert!(desk.record().is_empty());
    assert!(read(&back(&mut c, &json!(real), says("once"))).0);
    // The next one is nothing like it.
    let next = begin(&mut c)["requestState"].as_str().unwrap().to_owned();
    assert!(next.bytes().zip(real.bytes()).filter(|(a, b)| a == b).count() < 16, "{real} {next}");
}

#[test]
fn only_a_chat_that_is_vouched_for_gets_the_longer_time() {
    assert!(server::IN_CHAT > Duration::from_secs(600) && server::PATIENCE == Duration::from_secs(60));
    let desk = hasty(200, 60_000);
    let mut c = desk.friend();
    let r = begin(&mut c);
    std::thread::sleep(Duration::from_millis(500));
    assert!(read(&back(&mut c, &r["requestState"], says("once"))).0);
    // One that only says the same has the window's time.
    desk.person.away.store(true, Ordering::SeqCst);
    let mut c = desk.client();
    c.can = desk.friend().can;
    let from = Instant::now();
    has(&c.act("Form", risky()).1, NOTHING);
    assert!(from.elapsed() < Duration::from_secs(5));
    assert_eq!(desk.record(), ["import"]);
}

#[test]
fn a_yes_is_not_for_what_the_control_has_become_since() {
    let desk = form();
    let mut c = desk.friend();
    let steps = json!([{"do": "click", "target": "e5", "risky": true}]);
    // It is the button "Import…". An agent that was told so would be stopped by its new name already.
    let params = json!({"name": "act", "arguments": {"app": "Form", "steps": steps}});
    let ask = |c: &mut Client, extra: Value| {
        let mut all = params.clone();
        all.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        c.ask("tools/call", all)
    };
    let r = ask(&mut c, json!({}))["result"].clone();
    has(r["inputRequests"]["allow"]["params"]["message"].as_str().unwrap(), "“Import…”");
    // It has been a while.
    let at = desk.fake.world().apps[0].widgets.iter().position(|w| w.control.label == "Import…").unwrap();
    let rename = |label: &str| desk.fake.world().apps[0].widgets[at].control.label = label.to_owned();
    rename("Delete everything");
    let answer = json!({"requestState": r["requestState"], "inputResponses": says("once")});
    // They are asked about that, and say no.
    let r = ask(&mut c, answer.clone())["result"].clone();
    let message = r["inputRequests"]["allow"]["params"]["message"].as_str().unwrap();
    has(message, "Something changed since your yes, so once more: click “Delete everything”");
    let no = json!({"requestState": r["requestState"], "inputResponses": says("no")});
    has(&read(&ask(&mut c, no)).1, NO);
    assert!(desk.record().is_empty());
    // Nor does the same yes do for it once it is back.
    rename("Import…");
    assert_eq!(ask(&mut c, answer)["error"]["code"], -32602);
    assert!(desk.record().is_empty());
}

#[test]
fn what_does_not_fit_a_chat_is_asked_whole_in_the_window() {
    let desk = form();
    let around = "An agent wants to do this in Form: Click “”, in the window “New customer”. It is risky, the agent says. With “Plan”: “Free”, “Newsletter” off.";
    // Characters, not bytes.
    let fits = "é".repeat(300 - around.chars().count());
    let at = desk.fake.world().apps[0].widgets.iter().position(|w| w.control.label == "Import…").unwrap();
    let ask = |label: &str| {
        let mut c = desk.friend();
        desk.fake.world().apps[0].widgets[at].control.label = label.to_owned();
        let id = c.post_act("Form", json!([{"do": "click", "target": label, "risky": true}]));
        let answer = c.answer(id)["result"].clone();
        c.die();
        c.end.recv_timeout(LONG).unwrap();
        answer
    };
    let r = ask(&fits);
    let message = r["inputRequests"]["allow"]["params"]["message"].as_str().unwrap();
    assert_eq!(message.chars().count(), 300);
    assert!(desk.person.asked.lock().unwrap().is_empty());
    let long = format!("{fits}!");
    has(ask(&long)["content"][0]["text"].as_str().unwrap(), NO);
    let asked = desk.person.asked.lock().unwrap();
    assert_eq!(asked.len(), 1);
    has(
        &server::words(&asked[0], true),
        &format!("“{long}”\nIt is risky, the agent says.\nWith “Plan”: “Free”, “Newsletter” off\n"),
    );
}
