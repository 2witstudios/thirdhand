//! Whatever ends a call ends it soon: the client's word, its death, the person's stop.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{Desk, has, read};
use hands::fake::apps;
use serde_json::{Value, json};
use server::Served;

/// Three clicks that each leave a mark, in an app that takes 200 ms for each.
fn long(desk: &Desk) -> Value {
    desk.person.pace.slow.store(200, Ordering::SeqCst);
    desk.person.yes.store(true, Ordering::SeqCst);
    Value::from(vec![json!({"do": "click", "target": "Import"}); 3])
}

/// How many steps have reached an app.
fn sent(desk: &Desk) -> usize {
    desk.person.pace.begun.load(Ordering::SeqCst)
}

/// Waits until this many steps have begun: the last of them is under way.
fn begun(desk: &Desk, steps: usize) {
    let end = Instant::now() + common::LONG;
    while sent(desk) < steps {
        assert!(Instant::now() < end, "no step {steps}");
        pause(1);
    }
}

fn form() -> Desk {
    Desk::new(vec![apps::form(1)])
}

fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

#[test]
fn a_cancelled_call_lets_go_of_the_app_at_once() {
    let desk = form();
    let mut c = desk.client();
    let id = c.post_act("Form", json!([{"do": "wait", "target": "never there", "seconds": 30}]));
    pause(200);
    c.raw(
        &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}})
            .to_string(),
    );
    let from = Instant::now();
    assert!(c.look("Form").0);
    assert!(from.elapsed() < Duration::from_millis(300), "{:?}", from.elapsed());
    // And it isn't answered any more.
    assert_eq!(c.any(Duration::from_millis(300)), None);
}

#[test]
fn a_client_killed_in_the_middle_of_a_step_leaves_the_rest_undone() {
    let desk = form();
    let (mut c, steps) = (desk.client(), long(&desk));
    let id = c.post_act("Form", steps.clone());
    assert!(read(&c.answer(id)).0);
    assert_eq!((desk.record().len(), sent(&desk)), (3, 3), "all of it is done for one that stays");
    c.post_act("Form", steps);
    begun(&desk, 4);
    c.die();
    assert_eq!(c.end.recv_timeout(Duration::from_millis(500)), Ok(Served::Done));
    pause(700);
    // The step under way can't be called back.
    assert_eq!(sent(&desk), 4);
    assert!(desk.client().look("Form").0, "the app is free again");
}

#[test]
fn a_stop_in_the_middle_of_a_step_leaves_the_rest_undone() {
    let desk = form();
    let (mut c, steps) = (desk.client(), long(&desk));
    let id = c.post_act("Form", steps);
    begun(&desk, 1);
    desk.host.stop();
    let (ok, text) = read(&c.answer(id));
    assert!(!ok, "what wasn't done to the end is marked as an error");
    has(&text, "1 sent but NOT confirmed, 2 not run");
    has(&text, "Stopped by the person");
    assert_eq!(sent(&desk), 1);
}

#[test]
fn a_stop_during_a_wait_is_noticed_within_a_tenth_of_a_second() {
    let desk = form();
    let mut c = desk.client();
    let mut slowest = Duration::ZERO;
    for n in 0..10 {
        let id = c.post_act("Form", json!([{"do": "wait", "target": "never there", "seconds": 30}]));
        // At a different point of the wait each time.
        pause(100 + 17 * n);
        let from = Instant::now();
        desk.host.stop();
        let (ok, text) = read(&c.answer(id));
        slowest = slowest.max(from.elapsed());
        assert!(!ok);
        has(&text, "Stopped by the person");
        desk.person.yes.store(true, Ordering::SeqCst);
        assert_eq!(control(&desk, "resume"), (true, "resumed".into()));
    }
    assert!(slowest < Duration::from_millis(100), "{slowest:?}");
}

/// What the commands a person types get back.
fn control(desk: &Desk, want: &str) -> (bool, String) {
    let (from, mut to, _) = desk.connect(None);
    let result = server::link::ask(
        server::link::Want::named(want).unwrap(),
        &mut std::io::BufReader::new(from),
        &mut to,
    );
    (result.is_ok(), result.unwrap_or_else(|e| e))
}

#[test]
fn stop_refuses_everything_until_the_person_says_otherwise() {
    let mut desk = form();
    let mut c = desk.client();
    assert_eq!(control(&desk, "status"), (true, "ready".into()));
    assert_eq!(control(&desk, "resume"), (true, "not stopped".into()));
    assert_eq!(control(&desk, "stop"), (true, "stopped".into()));
    for (ok, text) in
        [c.look("Form"), c.look(""), c.act("Form", json!([{"do": "click", "target": "Import"}]))]
    {
        assert!(!ok);
        has(&text, "Stopped by the person");
    }
    assert_eq!(control(&desk, "status"), (true, "stopped".into()));
    // An agent can't resume by itself: the person is asked, and says no.
    assert_eq!(control(&desk, "resume"), (false, "the person kept it stopped".into()));
    assert!(!c.look("Form").0 && desk.record().is_empty());
    // Starting it again changes nothing.
    desk.host = Arc::new(Desk::host(&desk.fake, &desk.person, &desk.note));
    let mut c = desk.client();
    assert!(desk.host.is_stopped() && !c.look("Form").0);
    desk.person.yes.store(true, Ordering::SeqCst);
    assert_eq!(control(&desk, "resume"), (true, "resumed".into()));
    assert_eq!(desk.person.resumes.load(Ordering::SeqCst), 2);
    assert!(c.look("Form").0);
    assert!(!Desk::host(&desk.fake, &desk.person, &desk.note).is_stopped());
}

/// Two copies, as the stable one and a test one.
#[test]
fn a_stop_reaches_every_copy_and_a_yes_only_one() {
    let (mut one, mut two) = (form(), form());
    let copy = |desk: &Desk, other: &Desk| {
        let host = Desk::host(&desk.fake, &desk.person, &desk.note);
        Arc::new(host.stopping_also(vec![other.note.clone()]))
    };
    (one.host, two.host) = (copy(&one, &two), copy(&two, &one));
    two.host.look_at_note();
    assert!(!two.host.is_stopped(), "nobody stopped anything");
    one.host.stop();
    two.host.look_at_note();
    assert!(one.host.is_stopped() && two.host.is_stopped());
    assert!(!two.client().look("Form").0);
    one.person.yes.store(true, Ordering::SeqCst);
    assert_eq!(control(&one, "resume"), (true, "resumed".into()));
    one.host.look_at_note();
    two.host.look_at_note();
    assert!(!one.host.is_stopped() && two.host.is_stopped(), "a yes is for one copy");
    assert!(copy(&two, &one).is_stopped(), "also after its next start");
    // Any program can take a note away. That is nobody's yes.
    std::fs::remove_file(&two.note).unwrap();
    two.host.look_at_note();
    assert!(two.host.is_stopped());
}

#[test]
fn the_version_is_told_also_while_it_is_stopped() {
    let desk = form();
    desk.host.stop();
    assert_eq!(control(&desk, "version"), (true, env!("CARGO_PKG_VERSION").into()));
}

#[test]
fn quitting_is_answered_first() {
    let desk = form();
    let (from, mut to, end) = desk.connect(None);
    let said = server::link::ask(server::link::Want::Quit, &mut std::io::BufReader::new(from), &mut to);
    assert_eq!((said, end.recv_timeout(common::LONG)), (Ok("ended".into()), Ok(Served::Quit)));
}
