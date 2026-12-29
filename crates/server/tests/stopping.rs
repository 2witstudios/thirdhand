//! Whatever ends a call ends it soon: the client's word, its death, the person's stop.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::asking::{arguments, back, says};
use common::{Client, Desk, LONG, has, read};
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

fn cancel(c: &mut Client, id: &Value) {
    let params = json!({"requestId": id});
    c.raw(&json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": params}).to_string());
}

/// The request was answered with the question, and it is still the one the client cancels.
#[test]
fn a_question_whose_request_is_cancelled_is_over_and_no_late_yes_counts() {
    let desk = form();
    let mut c = desk.friend();
    let asked = c.ask("tools/call", json!({"name": "act", "arguments": arguments()}));
    let state = &asked["result"]["requestState"];
    assert!(state.is_string(), "{asked}");
    // Another request's end is nothing to it: the app stays with this agent.
    cancel(&mut c, &json!("another"));
    let mut other = desk.client();
    let (id, line) = other.message("tools/call", json!({"name": "look", "arguments": {"app": "Form"}}));
    other.raw(&line);
    assert_eq!(other.any(Duration::from_millis(300)), None);
    cancel(&mut c, &asked["id"]);
    let free = other.any(Duration::from_millis(500)).expect("the app is free again");
    assert!(free["id"] == id && read(&free).0, "{free}");
    let late = back(&mut c, state, says("once"));
    assert_eq!(late["error"]["code"], -32602, "{late}");
    assert_eq!((desk.record().len(), sent(&desk)), (0, 0));
}

/// The call that went on after a yes in the chat, and is now asked about in the window.
#[test]
fn a_window_whose_request_is_cancelled_closes_and_its_yes_counts_for_nothing() {
    let desk = form();
    let label = "Continue ".repeat(40).trim_end().to_owned();
    let at = desk.fake.world().apps[0].widgets.iter().position(|w| w.control.label == "Continue").unwrap();
    desk.fake.world().apps[0].widgets[at].control.label.clone_from(&label);
    desk.person.away.store(true, Ordering::SeqCst);
    // They say yes just as it closes.
    desk.person.yes.store(true, Ordering::SeqCst);
    let steps = json!([{"do": "click", "target": "Import", "risky": true}, {"do": "click", "target": label, "risky": true}]);
    let mut act = json!({"name": "act", "arguments": {"app": "Form", "steps": steps}});
    let mut c = desk.friend();
    act["requestState"] = c.ask("tools/call", act.clone())["result"]["requestState"].clone();
    act["inputResponses"] = says("once");
    let (id, line) = c.message("tools/call", act);
    c.raw(&line);
    let end = Instant::now() + LONG;
    while desk.person.asked.lock().unwrap().is_empty() {
        assert!(Instant::now() < end, "the window never came");
        pause(1);
    }
    cancel(&mut c, &json!(id));
    let from = Instant::now();
    assert!(desk.client().look("Form").0, "the app is free again");
    assert!(from.elapsed() < Duration::from_millis(300), "{:?}", from.elapsed());
    assert_eq!((desk.record().len(), sent(&desk)), (1, 1), "only what they had agreed to");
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
    let mut took = Vec::new();
    for n in 0..10 {
        let id = c.post_act("Form", json!([{"do": "wait", "target": "never there", "seconds": 30}]));
        // At a different point of the wait each time.
        pause(100 + 17 * n);
        let from = Instant::now();
        desk.host.stop();
        let (ok, text) = read(&c.answer(id));
        took.push(from.elapsed());
        assert!(!ok);
        has(&text, "Stopped by the person");
        desk.person.yes.store(true, Ordering::SeqCst);
        assert_eq!(control(&desk, "resume"), (true, "resumed".into()));
    }
    // A busy machine can hold up one of them. A stop that is noticed late each time still fails.
    took.sort();
    assert!(took[8] < Duration::from_millis(100) && took[9] < Duration::from_millis(300), "{took:?}");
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
    assert_eq!(control(&desk, "resume"), (false, "nobody allowed it, so it stays stopped".into()));
    assert!(!c.look("Form").0 && desk.record().is_empty());
    // Starting it again changes nothing.
    desk.host = Arc::new(Desk::host(&desk.fake, &desk.person, &desk.note));
    let mut c = desk.client();
    assert!(desk.host.is_stopped() && !c.look("Form").0);
    desk.person.yes.store(true, Ordering::SeqCst);
    assert_eq!(control(&desk, "resume"), (true, "resumed".into()));
    assert_eq!(desk.person.confirms.lock().unwrap().len(), 2);
    assert!(c.look("Form").0);
    assert!(!Desk::host(&desk.fake, &desk.person, &desk.note).is_stopped());
}

/// They press "Let agents go on" in the window that opening Third Hand shows, while `resume` still waits for its answer.
#[test]
fn a_no_to_resume_doesnt_claim_a_stop_that_is_over() {
    let desk = form();
    desk.host.stop();
    desk.person.away.store(true, Ordering::SeqCst);
    std::thread::scope(|all| {
        let resume = all.spawn(|| control(&desk, "resume"));
        while desk.person.confirms.lock().unwrap().is_empty() {
            pause(5);
        }
        desk.host.go_on().unwrap();
        desk.person.away.store(false, Ordering::SeqCst);
        assert_eq!(resume.join().unwrap(), (true, "not stopped".into()));
    });
    assert!(!desk.host.is_stopped() && !desk.note.exists());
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

/// The other way to stop has to be told by somebody: each agent hears of it once, and `status` says it each time.
#[test]
fn a_stop_key_that_doesnt_work_is_said() {
    let desk = form();
    let lost = |now| desk.person.lost.store(now, Ordering::SeqCst);
    let (mut one, mut two) = (desk.client(), desk.client());
    let said = |text: String| text.starts_with("Tell the person: The key is lost.\n\n");
    assert!(!said(one.look("Form").1));
    lost(true);
    assert_eq!(
        [one.look("Form"), one.look("Form"), two.look("Form")].map(|l| said(l.1)),
        [true, false, true]
    );
    assert_eq!(control(&desk, "status"), (true, "ready\nThe key is lost.".into()));
    lost(false);
    assert!(!said(one.look("Form").1));
    lost(true);
    assert!(said(one.look("Form").1), "it is lost once more");
}

/// A press can be lost while it is looked at.
#[test]
fn the_stop_key_is_only_looked_at_while_no_agent_is_at_work() {
    let desk = form();
    let mut c = desk.client();
    let id = c.post_act("Form", json!([{"do": "wait", "target": "never there", "seconds": 30}]));
    pause(200);
    // An answer doesn't matter here: the app is the other one's.
    desk.client().look("");
    assert_eq!(control(&desk, "status").1, "ready");
    desk.host.stop();
    c.answer(id);
    pause(50);
    assert_eq!(desk.host.stop_key(), None);
    let at_work = desk.person.at_work.lock().unwrap().clone();
    assert_eq!((at_work[0], at_work.last()), (false, Some(&false)));
    assert!(at_work[1..at_work.len() - 1].iter().all(|at| *at) && at_work.len() > 3, "{at_work:?}");
}

/// An agent can start `thirdhand resume` and write to the socket. Only a yes in the person's own window lets agents go on then.
#[test]
fn nothing_an_agent_can_say_lets_them_go_on_by_itself() {
    let desk = form();
    desk.host.stop();
    for want in ["mcp", "status", "version", "stop", "resume", "leave", "back", "go_on", "go on", "Resume"] {
        let (from, mut to, _) = desk.connect(None);
        std::io::Write::write_all(&mut to, format!("{}\n", json!({"thirdhand": 1, "want": want})).as_bytes())
            .unwrap();
        let mut said = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(from), &mut said).unwrap();
        let resumes = want == "resume";
        assert_eq!(said.contains("nobody allowed it, so it stays stopped"), resumes, "{want}: {said}");
        let asked = std::mem::take(&mut *desk.person.confirms.lock().unwrap());
        assert_eq!(
            asked.iter().filter(|a| a.contains("Let agents use")).count(),
            usize::from(resumes),
            "{want}"
        );
        assert!(desk.host.is_stopped() && desk.note.exists(), "{want}");
    }
    // Nor any call. The person would say yes to all of it.
    desk.person.yes.store(true, Ordering::SeqCst);
    for tool in ["look", "act", "resume", "go_on"] {
        let steps = json!([{"do": "click", "target": "Let agents go on"}]);
        for app in ["Form", "Third Hand", "thirdhand"] {
            let mut c = desk.client();
            let id = c.post("tools/call", json!({"name": tool, "arguments": {"app": app, "steps": steps}}));
            c.answer(id);
            assert!(desk.host.is_stopped(), "{tool} in {app}");
        }
    }
    assert!(desk.person.confirms.lock().unwrap().is_empty() && desk.record().is_empty());
}

#[test]
fn the_persons_own_button_lets_them_go_on_without_a_question() {
    let desk = form();
    desk.host.stop();
    assert_eq!(desk.host.go_on(), Ok("resumed"));
    assert!(desk.client().look("Form").0 && !desk.note.exists());
    assert!(desk.person.confirms.lock().unwrap().is_empty());
}
