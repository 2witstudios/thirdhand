//! A question at the person's phones and in the program's own window at once. The cipher is made up, so that this runs
//! everywhere: what the system's own does is tested where the system is.
#![allow(clippy::unwrap_used, clippy::panic)]

mod made_up;

use std::time::{Duration, Instant};

use asking::{Answer, Stops, Word};
use made_up::{Asked, Client, QUIET, heard, key, yes};
use serde_json::{Value, json};

const LONG: Duration = Duration::from_secs(60);

#[test]
fn it_goes_out_as_the_contract_has_it() {
    let mut c = Client::new(LONG);
    c.sends(&json!({}));
    let result = c.next()["result"].take();
    let asks = &result["inputRequests"]["allow"];
    assert_eq!(
        (&result["resultType"], &asks["method"]),
        (&json!("input_required"), &json!("elicitation/create"))
    );
    let params = &asks["params"];
    assert_eq!(
        params["message"],
        "An agent needs your leave. Answer on your phone, or in thirdhand's window on the PC."
    );
    assert_eq!(params["requestedSchema"]["properties"]["allow"]["enum"], json!(["once"]));
    let meta = params["_meta"].as_object().unwrap();
    assert_eq!(meta.len(), 2, "nothing that anyone else would answer: {meta:?}");
    assert_eq!(meta["dev.thirdhand/keys"], json!([key(1).id(), key(2).id()]));
}

/// A client that doesn't say that it takes it to a phone, or can't show a form, never gets one.
#[test]
fn only_a_client_that_names_it_is_asked() {
    for can in [
        json!({"elicitation": {}}),
        json!({"elicitation": {}, "extensions": {"dev.purepoint/resting-question": {}, "dev.purepoint/person-only": {}}}),
        json!({"extensions": {"dev.purepoint/signed-question": {}}}),
        json!({"elicitation": {"url": {}}, "extensions": {"dev.purepoint/signed-question": {}}}),
    ] {
        let mut c = Client::new(LONG);
        c.can = can;
        let call = c.sends(&json!({}));
        assert_eq!(c.result(call), "only the window", "{}", c.can);
    }
}

#[test]
fn a_right_yes_is_done_once() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    let sent = c.back(&asked, yes(&asked, 2));
    // Answered, which isn't done yet.
    c.is_told(&asked, "phone");
    assert_eq!(c.result(sent), "done");
    // The same once more finds nothing that waits.
    c.back(&asked, yes(&asked, 2));
    let refused = c.next();
    assert_eq!(refused["error"]["data"], json!({"dev.thirdhand/refused": true}), "{refused}");
    c.quiet();
}

/// The window stands there until the phone's yes was told, and a no in it still counts.
#[test]
fn a_no_in_the_window_beats_a_yes_that_isnt_done_yet() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    c.does(|here| here.minds = true);
    let sent = c.back(&asked, yes(&asked, 1));
    c.is_told(&asked, "phone");
    assert_eq!(c.result(sent), "No");
    assert_eq!(c.here.lock().unwrap().done, 0);
}

/// A wrong yes is none: nothing is done, the request waits, and the window can still answer.
#[test]
fn a_wrong_yes_leaves_it_open() {
    let taken = |yes: &Value, path: &str, to: Value| {
        let mut other = yes.clone();
        *other.pointer_mut(path).unwrap() = to;
        other
    };
    type Wrongs = fn(&Asked, &dyn Fn(&Value, &str, Value) -> Value) -> Value;
    let wrongs: [(&str, Wrongs); 7] = [
        ("a phone that isn't connected", |asked, _| yes(asked, 3)),
        ("another phone's name", |asked, taken| {
            taken(&yes(asked, 1), "/_meta/dev.thirdhand~1signed/key", json!(key(2).id()))
        }),
        ("a word that isn't offered", |asked, taken| taken(&yes(asked, 1), "/content/allow", json!("job"))),
        ("PurePoint's word for it", |_, _| {
            let by = json!({"dev.purepoint/answered-by": "person"});
            json!({"action": "accept", "content": {"allow": "once"}, "_meta": by})
        }),
        ("a field that isn't known", |asked, _| {
            let mut more = yes(asked, 1);
            more["by"] = json!("person");
            more
        }),
        ("the end of another question", |_, _| heard("AAAA")),
        ("its own end, which nobody told of", |asked, _| heard(&asked.id)),
    ];
    for (what, wrong) in wrongs {
        let mut c = Client::new(LONG);
        let asked = c.asked();
        let sent = c.back(&asked, wrong(&asked, &taken));
        c.quiet();
        c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
        c.is_told(&asked, "window");
        assert_eq!(c.result(sent), "done", "{what}");
        c.quiet();
    }
}

#[test]
fn a_phone_that_is_taken_off_says_nothing_more() {
    let mut c = Client::new(Duration::from_millis(400));
    let asked = c.asked();
    c.does(|here| here.keys.truncate(1));
    let sent = c.back(&asked, yes(&asked, 2));
    c.is_told(&asked, "time");
    assert_eq!(c.result(sent), "The person was asked and didn't answer in time");
}

/// A field that isn't known can spoil a yes, and never a no.
#[test]
fn a_no_and_a_plain_cancel_end_it() {
    for (answer, answered, says) in [
        (json!({"action": "decline"}), true, "The person couldn't be asked, or said no"),
        (json!({"action": "decline", "by": "x"}), true, "The person couldn't be asked, or said no"),
        (json!({"action": "cancel"}), false, "The person couldn't be asked"),
    ] {
        let mut c = Client::new(LONG);
        let asked = c.asked();
        let sent = c.back(&asked, answer);
        if answered {
            c.is_told(&asked, "phone");
        }
        assert_eq!(c.result(sent), says);
        c.quiet();
    }
}

/// After each of these the client asks for the result, which is only words. A yes that comes in place of that is late.
#[test]
fn an_end_without_an_answer_is_told_and_nothing_is_done() {
    for late in [false, true] {
        for (how, stops, says) in [
            ("time", None, "The person was asked and didn't answer in time"),
            ("stopped", Some(Stops::Stopped), "The question was withdrawn before the person answered it"),
            ("locked", Some(Stops::Locked), "The computer was locked before this could be done"),
        ] {
            let mut c = Client::new(if stops.is_none() { Duration::from_millis(200) } else { LONG });
            let asked = c.asked();
            c.does(|here| here.stops = stops);
            c.is_told(&asked, how);
            // Unlocked again, and a yes in the window: neither brings it back.
            c.does(|here| (here.stops, here.window) = (None, Some(Answer::Yes(Word::Once))));
            let sent = c.back(&asked, if late { yes(&asked, 1) } else { heard(&asked.id) });
            assert_eq!(c.result(sent), says);
            c.quiet();
        }
    }
}

#[test]
fn an_answer_in_the_window_ends_it_at_the_phones() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    c.does(|here| here.window = Some(Answer::No));
    c.is_told(&asked, "window");
    let sent = c.back(&asked, heard(&asked.id));
    assert_eq!(c.result(sent), "No");

    // A yes is done once the client is there to hear of it, and an answer that crosses it is as good.
    for crosses in [false, true] {
        let mut c = Client::new(LONG);
        let asked = c.asked();
        c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
        c.is_told(&asked, "window");
        c.quiet();
        let sent = c.back(&asked, if crosses { yes(&asked, 1) } else { heard(&asked.id) });
        assert_eq!(c.result(sent), "done");
        // One end for each question.
        c.quiet();
    }
}

/// The window's yes at the last moment keeps its 10 seconds.
#[test]
fn a_yes_in_the_window_outlasts_the_time_of_the_question() {
    let mut c = Client::new(Duration::from_millis(400));
    let asked = c.asked();
    std::thread::sleep(Duration::from_millis(100));
    c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
    c.is_told(&asked, "window");
    std::thread::sleep(Duration::from_millis(600));
    let sent = c.back(&asked, heard(&asked.id));
    assert_eq!(c.result(sent), "done");
}

#[test]
fn a_yes_in_the_window_is_lost_by_a_lock_a_no_or_the_wrong_word() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
    c.is_told(&asked, "window");
    c.does(|here| here.stops = Some(Stops::Locked));
    std::thread::sleep(QUIET);
    c.does(|here| here.stops = None);
    let sent = c.back(&asked, heard(&asked.id));
    assert_eq!(c.result(sent), "The computer was locked before this could be done");

    for wrong in [
        json!({"action": "cancel"}),
        json!({"action": "decline"}),
        json!({"action": "decline", "by": "x"}),
        json!({"action": "cancel", "_meta": {"dev.thirdhand/ended": 1}}),
        json!({"action": "agree"}),
        json!({}),
        Value::Null,
        heard("AAAA"),
    ] {
        let mut c = Client::new(LONG);
        let asked = c.asked();
        c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
        c.is_told(&asked, "window");
        let sent = c.back(&asked, wrong.clone());
        assert_eq!(c.result(sent), "The person couldn't be asked", "{wrong}");
    }
}

/// Nobody would hear that it was done, so it isn't.
#[test]
fn a_yes_in_the_window_waits_ten_seconds() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
    c.is_told(&asked, "window");
    let since = Instant::now();
    std::thread::sleep(Duration::from_millis(10_400));
    let sent = c.back(&asked, heard(&asked.id));
    assert_eq!(c.result(sent), "The person couldn't be asked", "after {:?}", since.elapsed());
}

/// After a wrong answer the question goes on, and either request can be named.
#[test]
fn a_call_cancelled_after_a_wrong_answer_is_over() {
    for first in [true, false] {
        let mut c = Client::new(LONG);
        let asked = c.asked();
        let sent = c.back(&asked, yes(&asked, 3));
        c.quiet();
        c.cancels(if first { asked.request } else { sent });
        c.quiet();
        c.does(|here| here.window = Some(Answer::Yes(Word::Once)));
        c.quiet();
        assert_eq!(c.here.lock().unwrap().done, 0, "the first was named: {first}");
    }
}

#[test]
fn a_cancelled_call_ends_it_without_a_word() {
    let mut c = Client::new(LONG);
    let asked = c.asked();
    c.cancels(asked.request);
    c.quiet();
    c.back(&asked, yes(&asked, 1));
    assert_eq!(c.next()["error"]["data"], json!({"dev.thirdhand/refused": true}));
}
