//! A question that nobody answers rests: what the client gets then, and what comes back once the person opens it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::asking::{NO, NOTHING, form, hasty, risky, says};
use common::resting::{REFUSED, Sent, act, again, asleep, ended, goes, keeps, news, pause};
use common::{Desk, Friend, Paced, TheirWindow, has, read};
use engine::engine::{Engine, Limits};
use serde_json::{Value, json};
use server::Host;

fn renamed(desk: &Desk, label: &str, to: &str) {
    let mut world = desk.fake.world();
    let at = world.apps[0].widgets.iter().position(|w| w.control.label == label).unwrap();
    if to.is_empty() {
        world.apps[0].widgets[at].hidden = true;
    } else {
        world.apps[0].widgets[at].control.label = to.to_owned();
    }
}

#[test]
fn one_that_rests_can_be_opened_and_is_then_done_once() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let rests = asleep(&mut c);
    // The app is free meanwhile, also for another agent's question.
    let mut other = keeps(&desk, "b");
    assert!(desk.client().look("Form").0);
    let theirs = Sent::of(&other.ask("tools/call", act(&risky())));
    read(&goes(&mut other, &act(&risky()), &theirs.state, says("no")));
    let open = Sent::of(&goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time"))));
    assert!(open.open() != rests.rests("time") && open.state != rests.state);
    assert!(open.meta["dev.thirdhand/changed"].is_null(), "{open:?}");
    has(&open.message, "“Import…”");
    assert!(desk.record().is_empty());
    let done = goes(&mut c, &act(&risky()), &open.state, says("once"));
    assert!(read(&done).0 && done["result"]["_meta"]["dev.thirdhand/over"].is_null(), "{done}");
    assert_eq!(desk.record(), ["import"]);
    // Its agent can ask the next one.
    Sent::of(&c.ask("tools/call", act(&risky()))).open();
}

/// PurePoint's word for it may never come.
#[test]
fn without_a_request_that_waits_the_client_hears_that_it_rests() {
    let desk = hasty(200, 300);
    let mut c = keeps(&desk, "a");
    let asked = Sent::of(&c.ask("tools/call", act(&risky())));
    assert_eq!(news(&mut c), json!({"id": asked.open(), "how": "rests"}));
    assert!(desk.client().look("Form").0);
    // It keeps the state that the client has.
    let open = Sent::of(&goes(&mut c, &act(&risky()), &asked.state, again(asked.open())));
    // This one rests again after its time.
    assert_eq!(news(&mut c), json!({"id": open.open(), "how": "rests"}));
    // Its word crossed ours.
    let rests = Sent::of(&goes(&mut c, &act(&risky()), &open.state, says("timeout")));
    assert!(rests.rests("time") != open.open());
    assert_eq!(c.any(Duration::from_millis(400)), None, "it is told once");
}

#[test]
fn a_client_that_cannot_keep_one_hears_nothing_of_that() {
    let desk = hasty(200, 60_000);
    // It isn't vouched for, whatever it says.
    let mut stranger = desk.client();
    stranger.can = keeps(&desk, "a").can;
    desk.person.away.store(true, Ordering::SeqCst);
    has(&read(&stranger.ask("tools/call", act(&risky()))).1, NOTHING);
    let mut c = desk.friend();
    let asked = Sent::of(&c.ask("tools/call", act(&risky())));
    assert!(asked.meta["dev.thirdhand/id"].is_null(), "{asked:?}");
    has(&read(&goes(&mut c, &act(&risky()), &asked.state, says("timeout"))).1, NOTHING);
    // Nor does it hear of what doesn't fit but that.
    let steps = json!([{"do": "click", "target": "e5", "risky": true}]);
    let asked = Sent::of(&c.ask("tools/call", act(&steps)));
    renamed(&desk, "Import…", "Import all");
    let next = Sent::of(&goes(&mut c, &act(&steps), &asked.state, says("once")));
    let no = goes(&mut c, &act(&steps), &asked.state, says("once"));
    assert!(no["error"]["code"] == -32602 && no["error"]["data"].is_null(), "{no}");
    has(&read(&goes(&mut c, &act(&steps), &next.state, says("no"))).1, NO);
    assert!(desk.client().look("Form").0 && desk.record().is_empty());
}

#[test]
fn a_yes_that_comes_too_late_does_nothing_and_it_rests_on() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let first = asleep(&mut c);
    let late = Sent::of(&goes(&mut c, &act(&risky()), &first.state, says("once")));
    assert!(late.rests("time") != first.rests("time") && late.state != first.state);
    pause(100);
    assert!(desk.record().is_empty());
    let open = Sent::of(&goes(&mut c, &act(&risky()), &late.state, again(late.rests("time"))));
    // While the newer one is open, nothing that belongs to an older one does anything to it.
    for (state, given) in [
        (&first.state, says("once")),
        (&late.state, says("once")),
        (&late.state, again(late.rests("time"))),
        (&late.state, says("withdrawn")),
        (&open.state, again(open.open())),
        (&open.state, ended(open.open())),
    ] {
        let no = goes(&mut c, &act(&risky()), state, given);
        assert_eq!(no["error"]["data"], json!({REFUSED: true}), "{no}");
    }
    // One that was never ours isn't told so: whatever it was about is over.
    let no = goes(&mut c, &act(&risky()), &json!("never"), says("once"));
    assert!(no["error"]["code"] == -32602 && no["error"]["data"].is_null(), "{no}");
    assert!(desk.record().is_empty());
    assert!(read(&goes(&mut c, &act(&risky()), &open.state, says("once"))).0);
    assert_eq!(desk.record(), ["import"]);
}

#[test]
fn an_again_that_does_not_fit_changes_nothing() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let rests = asleep(&mut c);
    let id = rests.rests("time").to_owned();
    let refused = |no: &Value| assert_eq!(no["error"]["data"], json!({REFUSED: true}), "{no}");
    refused(&goes(&mut c, &act(&risky()), &rests.state, again("another")));
    refused(&goes(&mut c, &act(&risky()), &rests.state, ended(&id)));
    // Nor does the cancel of such a request, which has had its answer.
    let no = goes(&mut c, &act(&risky()), &rests.state, again("another"));
    let gone =
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": no["id"]}});
    c.raw(&gone.to_string());
    // Without the rules that would hold, or with some that can't be read.
    let caller = c.caller.take();
    refused(&goes(&mut c, &act(&risky()), &rests.state, again(&id)));
    c.caller = Some(json!({"name": "tests", "layers": "none"}));
    refused(&goes(&mut c, &act(&risky()), &rests.state, again(&id)));
    c.caller = caller;
    // Another call isn't this one.
    let other = act(&json!([{"do": "click", "target": "Continue", "risky": true}]));
    assert_eq!(goes(&mut c, &other, &rests.state, again(&id))["error"]["code"], -32602);
    assert_eq!(c.any(Duration::from_millis(100)), None);
    // Of two at once one gets the question, and it stays open.
    let mut call = act(&risky());
    call["requestState"] = rests.state.clone();
    call["inputResponses"] = again(&id);
    let ids = [c.post("tools/call", call.clone()), c.post("tools/call", call)];
    let [one, two] = ids.map(|id| c.answer(id));
    refused(&two);
    assert!(read(&goes(&mut c, &act(&risky()), &Sent::of(&one).state, says("once"))).0);
    assert_eq!(desk.record(), ["import"]);
}

/// Known by its process only until its introduction is taken back.
struct Fickle(Arc<std::sync::atomic::AtomicBool>);

impl server::Who for Fickle {
    fn is(&self, peer: &server::Peer, says: &str) -> server::Known {
        let known = Friend.is(peer, says);
        server::Known {
            speaks_for_person: known.speaks_for_person && !self.0.load(Ordering::SeqCst),
            ..known
        }
    }
}

#[test]
fn who_is_no_longer_vouched_for_opens_nothing() {
    let mut desk = form();
    let gone = Arc::default();
    let who = Box::new(Fickle(Arc::clone(&gone)));
    desk.host = Arc::new(Desk::host_with(&desk.fake, &desk.person, &desk.note, who));
    let mut c = keeps(&desk, "a");
    let rests = asleep(&mut c);
    gone.store(true, Ordering::SeqCst);
    let no = goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time")));
    assert_eq!(no["error"]["data"], json!({REFUSED: true}), "{no}");
    gone.store(false, Ordering::SeqCst);
    Sent::of(&goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time")))).open();
}

#[test]
fn a_no_counts_whenever_it_comes() {
    for open in [false, true] {
        let desk = form();
        let mut c = keeps(&desk, "a");
        let rests = asleep(&mut c);
        if open {
            Sent::of(&goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time")))).open();
        }
        // With the state of the one that rested, also while the next is open.
        let (ok, text) = read(&goes(&mut c, &act(&risky()), &rests.state, says("no")));
        assert!(!ok);
        has(&text, NO);
        assert!(desk.client().look("Form").0 && desk.record().is_empty());
        Sent::of(&c.ask("tools/call", act(&risky()))).open();
    }
}

#[test]
fn what_is_there_by_then_is_what_is_asked() {
    let desk = form();
    let steps = json!([{"do": "click", "target": "e5", "risky": true}]);
    let mut c = keeps(&desk, "a");
    let asked = Sent::of(&c.ask("tools/call", act(&steps)));
    let rests = Sent::of(&goes(&mut c, &act(&steps), &asked.state, says("timeout")));
    renamed(&desk, "Import…", "Delete everything");
    let open = Sent::of(&goes(&mut c, &act(&steps), &rests.state, again(rests.rests("time"))));
    assert_eq!(open.meta["dev.thirdhand/changed"], true);
    has(&open.message, "“Delete everything”");
    assert!(!open.message.contains("changed"), "those words are PurePoint's: {}", open.message);
    // And then there is nothing left of it.
    let rests = Sent::of(&goes(&mut c, &act(&steps), &open.state, says("timeout")));
    renamed(&desk, "Delete everything", "");
    let gone = goes(&mut c, &act(&steps), &rests.state, again(rests.rests("time")));
    assert!(!read(&gone).0 && gone["result"]["_meta"]["dev.thirdhand/over"] == "gone", "{gone}");
    assert!(desk.record().is_empty());
    Sent::of(&c.ask("tools/call", act(&json!([{"do": "click", "target": "Continue", "risky": true}]))))
        .open();
}

#[test]
fn the_rules_that_come_with_it_hold() {
    for (answer, never) in [("never", true), ("allow", false)] {
        let desk = form();
        let mut c = keeps(&desk, "a");
        let import = json!([{"do": "click", "target": "Import"}]);
        let asked = Sent::of(&c.ask("tools/call", act(&import)));
        assert!(asked.offers.as_array().unwrap().len() > 1, "{asked:?}");
        let rests = Sent::of(&goes(&mut c, &act(&import), &asked.state, says("timeout")));
        let now = json!({"id": "now", "what": "unclear", "app": "*", "answer": answer});
        let caller = c.caller.as_mut().unwrap();
        if never {
            caller["layers"][0]["rules"].as_array_mut().unwrap().push(now);
        } else {
            // What they said "always" to since.
            caller["kept"] = json!([now]);
        }
        let back = goes(&mut c, &act(&import), &rests.state, again(rests.rests("time")));
        if never {
            assert!(!read(&back).0 && back["result"]["_meta"]["dev.thirdhand/over"] == "never", "{back}");
            assert!(desk.record().is_empty());
        } else {
            // They opened it, and may want to say no.
            let open = Sent::of(&back);
            assert_eq!(open.offers, json!(["once"]));
            has(&read(&goes(&mut c, &act(&import), &open.state, says("no"))).1, NO);
            assert!(desk.record().is_empty());
        }
    }
}

#[test]
fn what_was_done_before_it_is_not_done_again() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let steps = json!([{"do": "click", "target": "Import", "risky": true}, {"do": "click", "target": "Continue", "risky": true}]);
    let first = Sent::of(&c.ask("tools/call", act(&steps)));
    let second = Sent::of(&goes(&mut c, &act(&steps), &first.state, says("once")));
    has(&second.message, "“Continue”");
    let rests = Sent::of(&goes(&mut c, &act(&steps), &second.state, says("timeout")));
    let open = Sent::of(&goes(&mut c, &act(&steps), &rests.state, again(rests.rests("time"))));
    let (ok, text) = read(&goes(&mut c, &act(&steps), &open.state, says("once")));
    assert!(ok, "{text}");
    assert_eq!(
        (desk.record(), desk.person.pace.begun.load(Ordering::SeqCst)),
        (vec!["import".to_owned()], 2)
    );
}

/// It is opened while another agent is at work there, for longer than one waits for that.
#[test]
fn while_the_app_is_taken_it_rests_and_says_why() {
    let mut desk = form();
    let limits = Limits { turn: Duration::from_millis(300), ..Limits::default() };
    let hands = Arc::new(Paced(Arc::clone(&desk.fake), Arc::clone(&desk.person.pace)));
    let window = Box::new(TheirWindow(Arc::clone(&desk.person)));
    desk.host = Arc::new(Host::new(Engine::new(hands, limits), window, Box::new(Friend), desk.note.clone()));
    let (mut c, mut other) = (keeps(&desk, "a"), keeps(&desk, "b"));
    let rests = asleep(&mut c);
    let theirs = Sent::of(&other.ask("tools/call", act(&risky())));
    let back = Sent::of(&goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time"))));
    assert!(back.rests("app") != rests.rests("time"));
    read(&goes(&mut other, &act(&risky()), &theirs.state, says("no")));
    Sent::of(&goes(&mut c, &act(&risky()), &back.state, again(back.rests("app")))).open();
}
