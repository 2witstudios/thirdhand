//! That a question is over is told to a client that names `dev.purepoint/resting-question`, and to no other.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::time::Duration;

use common::asking::{NOTHING, arguments, back, form, hasty, says};
use common::mute::{Mute, a_call, asks_with_no_room, look, stop};
use common::{Client, Desk, has, read};
use serde_json::{Value, json};

const ENDED: &str = "notifications/dev.thirdhand/ended";

fn hears(desk: &Desk) -> Client {
    let mut c = desk.friend();
    c.can["extensions"]["dev.purepoint/resting-question"] = json!({});
    c
}

/// Asks, and gives the request's number, the question's state and its ID, if it has one.
fn asked(c: &mut Client) -> (u64, Value, Option<String>) {
    let id = c.post("tools/call", json!({"name": "act", "arguments": arguments()}));
    let r = c.answer(id)["result"].clone();
    let mark = &r["inputRequests"]["allow"]["params"]["_meta"]["dev.thirdhand/id"];
    (id, r["requestState"].clone(), mark.as_str().map(str::to_owned))
}

/// The next that comes, which has to say this of that question.
fn is_told(c: &mut Client, id: &str, how: &str) {
    let news = c.any(common::LONG).unwrap();
    assert_eq!(news, json!({"jsonrpc": "2.0", "method": ENDED, "params": {"id": id, "how": how}}));
}

/// What a client sends for the result, once it has heard of the end.
fn fetches(c: &mut Client, state: &Value, id: &str) -> (bool, String) {
    let came = json!({"allow": {"action": "cancel", "_meta": {"dev.thirdhand/ended": id}}});
    read(&back(c, state, came))
}

fn hears_nothing(c: &mut Client) {
    assert_eq!(c.any(Duration::from_millis(300)), None);
}

#[test]
fn that_its_time_was_up_is_told_and_the_result_can_be_fetched() {
    let desk = hasty(60_000, 100);
    let mut c = hears(&desk);
    let (_, state, id) = asked(&mut c);
    is_told(&mut c, id.as_deref().unwrap(), "time");
    let (ok, text) = fetches(&mut c, &state, &id.unwrap());
    assert!(!ok);
    has(&text, NOTHING);
    hears_nothing(&mut c);
    assert!(desk.record().is_empty());
}

/// Two questions are never known by the same ID, and a yes that comes too late does nothing.
#[test]
fn a_yes_after_the_end_does_nothing() {
    let desk = hasty(60_000, 100);
    let mut c = hears(&desk);
    let (_, first, one) = asked(&mut c);
    is_told(&mut c, one.as_deref().unwrap(), "time");
    has(&read(&back(&mut c, &first, says("once"))).1, NOTHING);
    let (_, _, two) = asked(&mut c);
    assert_ne!(one, two);
    is_told(&mut c, &two.unwrap(), "time");
    assert!(desk.record().is_empty());
}

#[test]
fn that_the_person_stopped_it_is_told() {
    let desk = form();
    let mut c = hears(&desk);
    let (_, state, id) = asked(&mut c);
    desk.host.stop();
    is_told(&mut c, id.as_deref().unwrap(), "stopped");
    has(&fetches(&mut c, &state, &id.unwrap()).1, "Stopped by the person");
}

#[test]
fn an_answer_or_a_cancel_ends_it_without_a_word() {
    for (what, done) in [("once", 1), ("no", 0)] {
        let desk = form();
        let mut c = hears(&desk);
        let (_, state, id) = asked(&mut c);
        assert!(id.is_some());
        back(&mut c, &state, says(what));
        hears_nothing(&mut c);
        assert_eq!(desk.record().len(), done, "{what}");
    }
    let desk = form();
    let mut c = hears(&desk);
    let (id, ..) = asked(&mut c);
    c.raw(
        &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}})
            .to_string(),
    );
    hears_nothing(&mut c);
}

/// What others get stays as it was, byte for byte.
#[test]
fn a_client_that_does_not_name_it_hears_nothing() {
    let desk = hasty(60_000, 100);
    let mut c = desk.friend();
    let (_, state, id) = asked(&mut c);
    assert_eq!(id, None);
    hears_nothing(&mut c);
    has(&read(&back(&mut c, &state, says("timeout"))).1, NOTHING);
}

/// It crosses an answer that is on its way: that request gets the result, and nothing comes after it.
#[test]
fn a_request_that_crosses_the_end_gets_the_result() {
    for wait in (90..110).chain(90..110) {
        let desk = hasty(60_000, 100);
        let mut c = hears(&desk);
        let (_, state, id) = asked(&mut c);
        std::thread::sleep(Duration::from_millis(wait));
        let params = json!({"name": "act", "arguments": arguments(), "requestState": state, "inputResponses": says("no")});
        let sent = c.post("tools/call", params);
        let mut came = c.any(common::LONG).unwrap();
        if came["method"] == ENDED {
            assert_eq!(came["params"]["id"].as_str(), id.as_deref());
            came = c.any(common::LONG).unwrap();
        }
        assert_eq!(came["id"], sent, "after {wait} ms: {came}");
        assert_eq!(c.any(Duration::from_millis(5)), None);
        assert!(desk.record().is_empty());
    }
}

/// It never saw the question, so there is no end to tell of: the result comes in place of both.
#[test]
fn a_client_that_reads_only_once_it_is_over_gets_the_result() {
    let desk = form();
    let (mute, mut client) = (Mute::new(&desk), hears(&desk));
    let call = a_call(&mut client);
    let fills = || assert!(mute.fill(2, || client.message("tools/list", json!({}))) > 0);
    asks_with_no_room(&desk, || mute.send(call), fills);
    stop(&desk);
    // Once the app is free the call is over.
    look(&desk);
    let (said, mute) = mute.answer();
    has(&said, "Stopped by the person");
    assert!(!mute.rest().0.contains(ENDED));
}
