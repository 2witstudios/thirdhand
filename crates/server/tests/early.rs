//! A client that speaks for the person, and whose first call is here before that is known.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use common::asking::risky;
use common::{Desk, TheirWindow, read};
use engine::rules::{Caller, Level};
use engine::{Engine, Limits};
use serde_json::json;
use server::{Host, Known, Peer, Who};

/// It is known once `comes` is set, and until then it is waited for.
struct Late {
    comes: Arc<AtomicBool>,
    gives_up: bool,
    /// Asks the person, and says so.
    tells: bool,
}

impl Who for Late {
    fn is(&self, _: &Peer, says: &str) -> Known {
        let known = self.comes.load(Ordering::SeqCst);
        // What the computer's own rules say beside those that come with each call: nothing.
        let caller = Caller { name: says.to_owned(), ..Caller::at(Level::Ask) };
        let caller = if known { Caller { layers: Vec::new(), ..caller } } else { caller };
        Known { caller, speaks_for_person: known }
    }

    fn waits(&self, _: &Peer, tells: &dyn Fn(Duration), over: &dyn Fn() -> bool) -> bool {
        if self.tells {
            tells(Duration::from_secs(60));
        }
        while !self.gives_up && !self.comes.load(Ordering::SeqCst) && !over() {
            std::thread::park_timeout(Duration::from_millis(5));
        }
        self.comes.load(Ordering::SeqCst)
    }
}

fn desk(gives_up: bool) -> (Desk, Arc<AtomicBool>) {
    let (mut desk, comes) = (common::asking::form(), Arc::new(AtomicBool::new(false)));
    let engine = Engine::new(Arc::clone(&desk.fake) as _, Limits::default());
    let who = Box::new(Late { comes: Arc::clone(&comes), gives_up, tells: false });
    desk.host =
        Arc::new(Host::new(engine, Box::new(TheirWindow(Arc::clone(&desk.person))), who, desk.note.clone()));
    (desk, comes)
}

fn never() -> serde_json::Value {
    let never = json!([{"id": "no", "answer": "never", "app": "*"}]);
    json!({"agent": "ag-1", "name": "Notes", "machine": "studio", "job": "turn-1", "kept": [],
        "layers": [{"who": "machine", "name": "studio", "level": "full", "rules": never}]})
}

#[test]
fn its_rules_count_from_the_first_call() {
    let (desk, comes) = desk(false);
    let mut c = desk.friend();
    c.caller = Some(never());
    let id = c.post("tools/call", json!({"name": "act", "arguments": {"app": "Form", "steps": risky()}}));
    assert_eq!(c.any(Duration::from_millis(300)), None, "it didn't wait");
    comes.store(true, Ordering::SeqCst);
    let (fine, said) = read(&c.answer(id));
    assert!(!fine, "{said}");
    assert!(
        desk.record().is_empty() && desk.person.asked.lock().unwrap().is_empty(),
        "their never didn't count: {said}"
    );
}

#[test]
fn if_nobody_vouches_for_it_our_window_asks() {
    let (desk, _) = desk(true);
    let mut c = desk.friend();
    let _ = c.act("Form", risky());
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
}

#[test]
fn a_stop_or_the_end_of_the_call_ends_the_wait() {
    let (desk, _) = desk(false);
    let mut c = desk.friend();
    let id = c.post("tools/call", json!({"name": "act", "arguments": {"app": "Form", "steps": risky()}}));
    assert_eq!(c.any(Duration::from_millis(200)), None);
    let from = Instant::now();
    desk.host.stop();
    let (fine, said) = read(&c.answer(id));
    assert!(!fine && from.elapsed() < Duration::from_secs(5), "{said}");
    assert!(desk.record().is_empty() && desk.person.asked.lock().unwrap().is_empty());
}

/// The person has to say yes first, in our own window. Where they are isn't known, so the client hears of it at once.
#[test]
fn the_client_hears_that_the_person_is_asked_about_it() {
    let (mut desk, comes) = desk(false);
    let engine = Engine::new(Arc::clone(&desk.fake) as _, Limits::default());
    let who = Box::new(Late { comes: Arc::clone(&comes), gives_up: false, tells: true });
    let window = Box::new(TheirWindow(Arc::clone(&desk.person)));
    desk.host = Arc::new(Host::new(engine, window, who, desk.note.clone()));
    let mut c = desk.friend();
    let call = json!({"name": "act", "arguments": {"app": "Form", "steps": risky()}});
    let (id, line) = c.message("tools/call", call);
    let mut line: serde_json::Value = serde_json::from_str(&line).unwrap();
    line["params"]["_meta"]["progressToken"] = json!("t");
    c.raw(&line.to_string());
    let news = c.any(common::LONG).unwrap();
    let said = news["params"]["message"].as_str().unwrap_or_default();
    assert!(said.contains("for 60 seconds: thirdhand can't tell"), "{news}");
    comes.store(true, Ordering::SeqCst);
    assert_eq!(c.answer(id)["result"]["resultType"], "input_required", "then it asks in the chat");
}
