//! Somebody spoke for the person and doesn't any more, as when the person takes that back. Nothing goes on by what they
//! said: not the steps that are left, not a question, and no yes that was kept.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use common::asking::form;
use common::{Client, Desk, has, read};
use engine::rules::{Caller, Level};
use serde_json::{Value, json};
use server::{Known, Peer, Who};

/// Speaks for the person for as long as this is true, and is a stranger afterwards.
struct Until(Arc<AtomicBool>);

impl Who for Until {
    fn is(&self, _: &Peer, says: &str) -> Known {
        let speaks_for_person = self.0.load(Ordering::SeqCst);
        let mut caller = Caller { name: says.to_owned(), ..Caller::at(Level::Ask) };
        if speaks_for_person {
            caller.layers.clear();
        }
        Known { caller, speaks_for_person }
    }
}

fn desk() -> (Desk, Arc<AtomicBool>, Client) {
    let mut desk = form();
    let speaks = Arc::new(AtomicBool::new(true));
    let who = Box::new(Until(Arc::clone(&speaks)));
    desk.host = Arc::new(Desk::host_with(&desk.fake, &desk.person, &desk.note, who));
    let mut c = desk.friend();
    c.caller = Some(at("full"));
    (desk, speaks, c)
}

fn at(level: &str) -> Value {
    let every = json!([{"id": "every", "app": "*", "answer": "allow"}]);
    json!({"agent": "ag-1", "name": "Notes", "machine": "studio", "job": "turn-1", "kept": [],
        "layers": [{"who": "machine", "name": "studio", "level": level, "rules": every}]})
}

fn presses(n: usize) -> Value {
    json!(vec![json!({"do": "click", "target": "Import"}); n])
}

/// Begins three steps at Full, and gives the call while the first is being done.
fn under_way(desk: &Desk, c: &mut Client) -> u64 {
    desk.person.pace.slow.store(300, Ordering::SeqCst);
    let id = c.post_act("Form", presses(3));
    let end = Instant::now() + common::LONG;
    while desk.person.pace.begun.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < end, "no step begins");
        std::thread::sleep(Duration::from_millis(2));
    }
    id
}

#[test]
fn full_ends_between_two_steps() {
    let (desk, speaks, mut c) = desk();
    let id = under_way(&desk, &mut c);
    speaks.store(false, Ordering::SeqCst);
    let (fine, said) = read(&c.answer(id));
    assert!(!fine && desk.record().len() <= 1, "{said}");
    has(&said, "2 not run");
    has(&said, "doesn't speak for the person any more");
    // Whoever it is now is asked about, at our own window.
    let (fine, said) = c.act("Form", presses(1));
    assert!(!fine && desk.record().len() <= 1, "{said}");
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
}

/// The call can have been let in just before that was known.
#[test]
fn a_new_beginning_ends_what_runs_and_lets_agents_go_on() {
    let (desk, _, mut c) = desk();
    let id = under_way(&desk, &mut c);
    desk.host.begin_anew();
    let (fine, said) = read(&c.answer(id));
    assert!(!fine && desk.record().len() <= 1, "{said}");
    has(&said, "2 not run");
    has(&said, "by the person while this ran");
    assert!(!desk.host.is_stopped());
    let (fine, said) = c.act("Form", presses(1));
    assert!(fine, "{said}");
}

#[test]
fn a_new_beginning_takes_the_yeses_that_were_kept() {
    let (desk, _, mut c) = desk();
    c.caller = Some(at("ask"));
    let call = json!({"name": "act", "arguments": {"app": "Form", "steps": presses(1)}});
    let asked = c.ask("tools/call", call.clone());
    let mut again = call.clone();
    again["requestState"] = asked["result"]["requestState"].clone();
    again["inputResponses"] = json!({"allow": {"action": "accept", "content": {"allow": "job"},
        "_meta": {"dev.purepoint/answered-by": "person"}}});
    let first = c.ask("tools/call", again);
    assert!(read(&first).0, "{first}");
    assert!(read(&c.ask("tools/call", call.clone())).0, "it holds for the job");
    desk.host.begin_anew();
    let asked = c.ask("tools/call", call);
    assert_eq!(
        (&asked["result"]["resultType"], desk.record().len()),
        (&json!("input_required"), 2),
        "{asked}"
    );
}

/// The person's stop stays.
#[test]
fn a_new_beginning_ends_no_stop() {
    let (desk, _, mut c) = desk();
    desk.host.stop();
    desk.host.begin_anew();
    assert!(desk.host.is_stopped() && !c.act("Form", presses(1)).0 && desk.record().is_empty());
}
