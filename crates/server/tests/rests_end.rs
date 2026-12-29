//! What ends a question that rests, what the agent hears of it, and how many there can be.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::Write;
use std::time::{Duration, Instant};

use common::asking::{NOTHING, form, risky, says};
use common::resting::{Sent, act, again, asleep, ended, goes, keeps, news, pause};
use common::{Client, Desk, has, read};
use hands::fake::apps;
use serde_json::{Value, json};
use server::Served;

const HOUR: Duration = Duration::from_secs(60 * 60);

fn sleep(desk: &Desk, long: Duration) {
    desk.fake.world().slept += long;
}

/// What came of it, once the client heard that it ended.
fn fetch(c: &mut Client, rests: &Sent, how: &str) -> (bool, String) {
    let id = rests.rests("time").to_owned();
    assert_eq!(news(c), json!({"id": id, "how": how}));
    let out = goes(c, &act(&risky()), &rests.state, ended(&id));
    assert!(out["result"]["_meta"]["dev.thirdhand/over"].is_null(), "{out}");
    read(&out)
}

/// By the clock that goes on while the computer sleeps, and that nobody can set.
#[test]
fn it_is_over_after_eight_hours() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let mut rests = asleep(&mut c);
    sleep(&desk, 4 * HOUR);
    let open = Sent::of(&goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time"))));
    rests = Sent::of(&goes(&mut c, &act(&risky()), &open.state, says("timeout")));
    // It is the same question, so its hours are those from the beginning.
    desk.fake.world().date -= 5 * 60 * 60;
    sleep(&desk, 4 * HOUR - Duration::from_secs(60));
    assert_eq!(c.any(Duration::from_millis(700)), None);
    sleep(&desk, Duration::from_secs(60));
    let (ok, text) = fetch(&mut c, &rests, "time");
    assert!(!ok);
    has(&text, NOTHING);
    let late = goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time")));
    assert_eq!(late["error"]["code"], -32602, "{late}");
    assert!(desk.record().is_empty());
    // The next one has eight of its own.
    asleep(&mut c);
    assert_eq!(c.any(Duration::from_millis(700)), None);
}

#[test]
fn one_that_was_opened_in_time_can_be_answered_and_does_not_rest_again() {
    for yes in [true, false] {
        let desk = form();
        let mut c = keeps(&desk, "a");
        let rests = asleep(&mut c);
        let open = Sent::of(&goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time"))));
        sleep(&desk, 8 * HOUR);
        pause(600);
        let mut call = act(&risky());
        call["requestState"] = open.state.clone();
        call["inputResponses"] = says(if yes { "once" } else { "timeout" });
        let id = c.post("tools/call", call);
        // The answer says it all.
        let out = c.any(common::LONG).unwrap();
        assert_eq!(out["id"], id);
        let (ok, text) = read(&out);
        assert_eq!(
            (ok, text.contains(NOTHING), desk.record().len()),
            (yes, !yes, usize::from(yes)),
            "{text}"
        );
    }
}

/// Each question has eight hours of its own, also the next one of a call.
#[test]
fn the_next_one_of_a_call_does_not_inherit_the_hours() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let steps = json!([{"do": "click", "target": "Import", "risky": true}, {"do": "click", "target": "Continue", "risky": true}]);
    let first = Sent::of(&c.ask("tools/call", act(&steps)));
    sleep(&desk, 7 * HOUR);
    let second = Sent::of(&goes(&mut c, &act(&steps), &first.state, says("once")));
    let rests = Sent::of(&goes(&mut c, &act(&steps), &second.state, says("timeout")));
    sleep(&desk, 2 * HOUR);
    pause(700);
    Sent::of(&goes(&mut c, &act(&steps), &rests.state, again(rests.rests("time")))).open();
}

#[test]
fn the_persons_stop_ends_it() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let rests = asleep(&mut c);
    assert!(desk.host.stop());
    // Also if they let agents go on right after.
    desk.host.go_on().unwrap();
    let (ok, text) = fetch(&mut c, &rests, "stopped");
    assert!(!ok);
    has(&text, "Stopped by the person");
    Sent::of(&c.ask("tools/call", act(&risky()))).open();
}

/// Whoever stops the agent cancels the last request that was sent for it.
#[test]
fn a_cancelled_one_is_over_and_so_is_one_whose_client_is_gone() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let first = asleep(&mut c);
    let rests = Sent::of(&goes(&mut c, &act(&risky()), &first.state, says("once")));
    let gone =
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": rests.to}});
    c.raw(&gone.to_string());
    // The call is over, also for whoever comes with a state from before. "Refused" would say that it waits.
    for old in [&first, &rests] {
        let late = goes(&mut c, &act(&risky()), &old.state, again(old.rests("time")));
        assert!(late["error"]["code"] == -32602 && late["error"]["data"].is_null(), "{late}");
    }
    let mut c = keeps(&desk, "a");
    // Its place is free again.
    asleep(&mut c);
    c.die();
    assert_eq!(c.end.recv_timeout(Duration::from_secs(2)), Ok(Served::Done));
    asleep(&mut keeps(&desk, "a"));
}

#[test]
fn an_agent_has_one_question() {
    let desk = Desk::new(vec![apps::form(1), apps::orders(2)]);
    let mut c = keeps(&desk, "a");
    let another = "Another question of yours is waiting for the person. Wait for that first.";
    let open = Sent::of(&c.ask("tools/call", act(&risky())));
    let orders = json!({"name": "act", "arguments": {"app": "Orders", "steps": [{"do": "click", "target": "Mark as shipped", "risky": true}]}});
    has(&read(&c.ask("tools/call", orders.clone())).1, another);
    let rests = Sent::of(&goes(&mut c, &act(&risky()), &open.state, says("timeout")));
    // On another connection too.
    has(&read(&keeps(&desk, "a").ask("tools/call", act(&risky()))).1, another);
    // One that can't be told apart is its connection.
    let mut nameless = [0; 2].map(|_| {
        let mut c = keeps(&desk, "a");
        let caller = c.caller.as_mut().unwrap().as_object_mut().unwrap();
        caller.retain(|key, _| key != "agent" && key != "machine");
        c
    });
    for c in &mut nameless {
        asleep(c);
    }
    has(&read(&nameless[0].ask("tools/call", act(&risky()))).1, another);
    // The one that waits isn't touched by any of that.
    let open = Sent::of(&goes(&mut c, &act(&risky()), &rests.state, again(rests.rests("time"))));
    assert!(read(&goes(&mut c, &act(&risky()), &open.state, says("once"))).0);
    Sent::of(&c.ask("tools/call", orders)).open();
}

#[test]
fn a_computer_has_thirty_two_and_they_keep_no_call_of_the_client_away() {
    let desk = form();
    // All over one connection, as PurePoint has them.
    let mut c = keeps(&desk, "0");
    let name = |c: &mut Client, i: usize| c.caller.as_mut().unwrap()["agent"] = json!(i.to_string());
    let mut last = None;
    for i in 0..32 {
        name(&mut c, i);
        last = Some(asleep(&mut c));
    }
    name(&mut c, 32);
    has(&read(&c.ask("tools/call", act(&risky()))).1, "Too many questions are waiting on this computer.");
    assert!(c.look("Form").0);
    // One that is over makes room.
    name(&mut c, 31);
    read(&goes(&mut c, &act(&risky()), &last.unwrap().state, says("no")));
    name(&mut c, 32);
    Sent::of(&c.ask("tools/call", act(&risky()))).open();
}

/// Whether something is being done, or can be.
fn at_work(desk: &Desk) -> bool {
    desk.host.stop_key();
    *desk.person.at_work.lock().unwrap().last().unwrap()
}

/// It goes on once the update was given up. Otherwise the process is another one by then.
#[test]
fn an_update_does_not_wait_for_it() {
    let desk = form();
    let mut c = keeps(&desk, "a");
    let rests = asleep(&mut c);
    assert!(!at_work(&desk));
    let from = Instant::now();
    let (left, mut to, end) = desk.connect(None);
    to.write_all(b"{\"thirdhand\":1,\"want\":\"leave\"}\n").unwrap();
    let mut left = std::io::BufReader::new(left);
    let said: Value = serde_json::from_slice(&asking::line(&mut left).unwrap()).unwrap();
    assert!(said["ok"] == true && from.elapsed() < Duration::from_secs(2), "{said}");
    let mut call = act(&risky());
    call["requestState"] = rests.state.clone();
    call["inputResponses"] = again(rests.rests("time"));
    c.post("tools/call", call);
    assert_eq!(c.any(Duration::from_millis(300)), None);
    drop((to, left));
    end.recv_timeout(Duration::from_secs(2)).unwrap();
    let open = Sent::of(&c.any(common::LONG).unwrap());
    // An update would wait for this one.
    assert!(at_work(&desk));
    assert!(read(&goes(&mut c, &act(&risky()), &open.state, says("once"))).0);
}
