//! A question that rests, where its end or a cancel crosses what the client sends.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::asking::{NOTHING, form, hasty, risky, says};
use common::resting::{REFUSED, Sent, act, again, asleep, ended, goes, keeps, news, pause};
use common::{Client, Desk, Friend, Paced, TheirWindow, has, read};
use engine::engine::{Engine, Limits};
use serde_json::{Value, json};
use server::Host;

const EIGHT_HOURS: Duration = Duration::from_secs(8 * 60 * 60);

fn cancel(c: &mut Client, request: &Value) {
    let gone =
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": request}});
    c.raw(&gone.to_string());
}

/// Posts this without waiting for what comes back.
fn posts(c: &mut Client, call: &Value, state: &Value, given: Value) -> Value {
    let mut call = call.clone();
    call["requestState"] = state.clone();
    call["inputResponses"] = given;
    json!(c.post("tools/call", call))
}

/// Its call is over: nothing waits under any of these, and the agent can ask the next one.
#[track_caller]
fn is_over(desk: &Desk, c: &mut Client, all: &[&Sent]) {
    for one in all {
        let id = one.meta["dev.thirdhand/id"].as_str().or(one.meta["dev.thirdhand/rests"]["id"].as_str());
        let no = goes(c, &act(&risky()), &one.state, again(id.unwrap()));
        assert!(no["error"]["code"] == -32602 && no["error"]["data"].is_null(), "{no}");
    }
    assert!(desk.record().is_empty());
    assert!(desk.client().look("Form").0);
    Sent::of(&c.ask("tools/call", act(&risky()))).open();
}

/// One where another agent waits only so long for the app.
fn impatient() -> Desk {
    let mut desk = form();
    let limits = Limits { turn: Duration::from_millis(300), ..Limits::default() };
    let hands = Arc::new(Paced(Arc::clone(&desk.fake), Arc::clone(&desk.person.pace)));
    let window = Box::new(TheirWindow(Arc::clone(&desk.person)));
    desk.host = Arc::new(Host::new(Engine::new(hands, limits), window, Box::new(Friend), desk.note.clone()));
    desk
}

/// The agent hears of the steps before the question, and no step is done for it to hear that.
#[test]
fn what_was_done_before_it_is_told_at_its_end() {
    let steps = json!([{"do": "type", "target": "Full name", "text": "Ana"}, {"do": "click", "target": "Import", "risky": true}, {"do": "click", "target": "Continue"}]);
    for (how, says_so) in [("time", NOTHING), ("stopped", "Stopped by the person")] {
        let desk = form();
        let mut c = keeps(&desk, "a");
        let asked = Sent::of(&c.ask("tools/call", act(&steps)));
        let rests = Sent::of(&goes(&mut c, &act(&steps), &asked.state, says("timeout")));
        if how == "time" {
            desk.fake.world().slept += EIGHT_HOURS;
        } else {
            assert!(desk.host.stop());
            desk.host.go_on().unwrap();
        }
        let id = rests.rests("time");
        assert_eq!(news(&mut c), json!({"id": id, "how": how}));
        let begun = desk.person.pace.begun.load(Ordering::SeqCst);
        // An older state is refused, and the right one still gets it.
        let no = goes(&mut c, &act(&steps), &asked.state, ended(id));
        assert_eq!(no["error"]["data"], json!({REFUSED: true}), "{no}");
        let (ok, text) = read(&goes(&mut c, &act(&steps), &rests.state, ended(id)));
        assert!(!ok && text.contains("1. confirmed") && text.contains("3. not run"), "{text}");
        has(&text, says_so);
        assert!(desk.record().is_empty() && desk.person.pace.begun.load(Ordering::SeqCst) == begun);
        // Once.
        let no = goes(&mut c, &act(&steps), &rests.state, ended(id));
        assert!(no["error"]["code"] == -32602 && no["error"]["data"].is_null(), "{no}");
    }
}

/// Opened just as its time was up. PurePoint sends no second request.
#[test]
fn an_again_that_crosses_the_end_gets_the_result() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let rests = asleep(&mut c);
    desk.fake.world().slept += EIGHT_HOURS;
    assert_eq!(news(&mut c)["how"], "time");
    let (ok, text) = read(&goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time"))));
    assert!(!ok);
    has(&text, NOTHING);
    is_over(&desk, &mut c, &[&rests]);
}

/// Its time in the chat was up here first: then the last request is the one that brought the question.
#[test]
fn a_cancel_names_the_request_that_brought_the_question() {
    let desk = hasty(200, 300);
    let mut c = keeps(&desk, "a");
    let asked = Sent::of(&c.ask("tools/call", act(&risky())));
    assert_eq!(news(&mut c)["how"], "rests");
    cancel(&mut c, &asked.to);
    assert_eq!(c.any(Duration::from_millis(700)), None);
    is_over(&desk, &mut c, &[&asked]);
}

/// The one that brought `rests`, where an `again` found the app taken.
#[test]
fn a_cancel_names_the_request_that_brought_the_rest() {
    let desk = impatient();
    let (mut c, mut other) = (keeps(&desk, "a"), keeps(&desk, "b"));
    let first = asleep(&mut c);
    let theirs = Sent::of(&other.ask("tools/call", act(&risky())));
    let taken = Sent::of(&goes(&mut c, &act(&risky()), &first.state, again(first.rests("time"))));
    taken.rests("app");
    cancel(&mut c, &taken.to);
    assert_eq!(c.any(Duration::from_millis(700)), None);
    read(&goes(&mut other, &act(&risky()), &theirs.state, says("no")));
    is_over(&desk, &mut c, &[&first, &taken]);
}

/// The agent is stopped while its question is on the way back to the person.
#[test]
fn a_cancel_names_an_again_that_is_on_its_way() {
    let desk = form();
    let (mut c, mut other) = (keeps(&desk, "a"), keeps(&desk, "b"));
    let rests = asleep(&mut c);
    // Another agent has the app, so this one waits for it.
    let theirs = Sent::of(&other.ask("tools/call", act(&risky())));
    let on_its_way = posts(&mut c, &act(&risky()), &rests.state, again(rests.rests("time")));
    assert_eq!(c.any(Duration::from_millis(300)), None);
    cancel(&mut c, &on_its_way);
    pause(100);
    read(&goes(&mut other, &act(&risky()), &theirs.state, says("no")));
    assert_eq!(c.any(Duration::from_millis(700)), None, "nobody is asked, and nobody is told");
    is_over(&desk, &mut c, &[&rests]);
}

/// PurePoint's word that the time is up crosses ours that it rests.
#[test]
fn a_timeout_that_crosses_its_rest_leaves_one_question() {
    let desk = hasty(200, 300);
    let mut c = keeps(&desk, "a");
    let asked = Sent::of(&c.ask("tools/call", act(&risky())));
    assert_eq!(news(&mut c), json!({"id": asked.open(), "how": "rests"}));
    let rests = Sent::of(&goes(&mut c, &act(&risky()), &asked.state, says("timeout")));
    assert!(rests.rests("time") != asked.open() && rests.state != asked.state);
    // What it had before opens nothing by now.
    let no = goes(&mut c, &act(&risky()), &asked.state, again(asked.open()));
    assert_eq!(no["error"]["data"], json!({REFUSED: true}), "{no}");
    let open = Sent::of(&goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time"))));
    assert!(read(&goes(&mut c, &act(&risky()), &open.state, says("once"))).0);
    assert_eq!(desk.record(), ["import"]);
    assert_eq!(c.any(Duration::from_millis(500)), None);
}
