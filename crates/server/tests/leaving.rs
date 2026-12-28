//! thirdhand is exchanged for another version only when nothing is being done.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::{BufReader, PipeReader, PipeWriter};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use common::asking::{back, begin, risky, says as answers};
use common::{Desk, LONG, has, read};
use hands::fake::apps;
use serde_json::json;
use server::link::{self, Want};

/// What it said, and the connection, which is kept until it is dropped.
type Left = (Result<String, String>, (BufReader<PipeReader>, PipeWriter));

/// Asks it to leave.
fn leave(desk: &Desk) -> Receiver<Left> {
    wants(desk, Want::Leave)
}

fn wants(desk: &Desk, want: Want) -> Receiver<Left> {
    let (from, mut to, _) = desk.connect(None);
    let ((said, says), mut from) = (channel(), BufReader::new(from));
    std::thread::spawn(move || said.send((link::ask(want, &mut from, &mut to), (from, to))));
    says
}

fn soon() -> Duration {
    Duration::from_millis(150)
}

#[test]
fn it_leaves_after_the_call_under_way_and_takes_no_other() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.pace.slow.store(400, Ordering::SeqCst);
    let mut c = desk.client();
    let id = c.post_act("Form", json!([{"do": "click", "target": "Import"}]));
    let end = Instant::now() + LONG;
    while desk.person.pace.begun.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(1));
    }
    let says = leave(&desk);
    assert!(says.recv_timeout(soon()).is_err(), "not in the middle of a step");
    let (said, kept) = says.recv_timeout(LONG).unwrap();
    assert_eq!((said.is_ok(), desk.record().len()), (true, 1));
    assert!(read(&c.answer(id)).0, "the call is done to its end");
    let (ok, text) = c.look("Form");
    assert!(!ok);
    has(&text, "being updated");
    assert!(leave(&desk).recv_timeout(LONG).unwrap().0.is_err(), "one at a time");
    // Whoever wanted it is gone without having done it.
    drop(kept);
    while !c.look("Form").0 {
        assert!(Instant::now() < end, "it goes on");
    }
}

#[test]
fn it_never_leaves_an_open_question() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.person.away.store(true, Ordering::SeqCst);
    let mut c = desk.client();
    let id = c.post_act("Form", risky());
    let end = Instant::now() + LONG;
    while desk.person.asked.lock().unwrap().is_empty() {
        assert!(Instant::now() < end, "nothing was asked");
        std::thread::sleep(Duration::from_millis(1));
    }
    let says = leave(&desk);
    assert!(says.recv_timeout(soon()).is_err());
    desk.person.away.store(false, Ordering::SeqCst);
    c.answer(id);
    assert!(says.recv_timeout(LONG).unwrap().0.is_ok());
}

/// The question was given to the client, and the call waits for what its user says.
#[test]
fn nor_one_that_is_open_in_a_chat() {
    let desk = Desk::new(vec![apps::form(1)]);
    let mut c = desk.friend();
    let r = begin(&mut c);
    let says = leave(&desk);
    assert!(says.recv_timeout(soon()).is_err());
    assert!(read(&back(&mut c, &r["requestState"], answers("once"))).0);
    assert!(says.recv_timeout(LONG).unwrap().0.is_ok());
}

#[test]
fn what_became_of_an_update_is_told_once() {
    let mut desk = Desk::new(vec![apps::form(1)]);
    let host = Desk::host(&desk.fake, &desk.person, &desk.note);
    desk.host = Arc::new(host.tell_once("It went back to 0.2.0.".into()));
    let mut c = desk.client();
    let first = c.look("Form").1;
    assert!(first.starts_with("It went back to 0.2.0.\n\n"), "{first}");
    assert!(!c.look("Form").1.contains("went back"));
}

#[test]
fn going_back_to_the_version_before_takes_the_persons_yes() {
    let desk = Desk::new(vec![apps::form(1)]);
    let (said, _kept) = wants(&desk, Want::Back).recv_timeout(LONG).unwrap();
    assert_eq!(said, Err("no version from before is kept".into()));
    assert!(desk.person.confirms.lock().unwrap().is_empty());
    desk.person.kept.store(true, Ordering::SeqCst);
    let (said, _kept) = wants(&desk, Want::Back).recv_timeout(LONG).unwrap();
    assert_eq!(said, Err("the person didn't agree to go back".into()));
    assert!(desk.client().look("Form").0, "it goes on");
    desk.person.yes.store(true, Ordering::SeqCst);
    let (said, _kept) = wants(&desk, Want::Back).recv_timeout(LONG).unwrap();
    // Whoever exchanges it hears which version they agreed to.
    assert!(said == Ok("0.0.9".into()) && !desk.client().look("Form").0);
    has(&desk.person.confirms.lock().unwrap()[1], "Change thirdhand to version 0.0.9?");
}

/// Whoever wanted it may never come back, and holds the connection all the same.
#[test]
fn nobody_keeps_agents_out_for_long() {
    let mut desk = Desk::new(vec![apps::form(1)]);
    let host = Desk::host(&desk.fake, &desk.person, &desk.note);
    desk.host = Arc::new(host.waiting_at_most(soon(), soon()));
    let (said, first) = leave(&desk).recv_timeout(LONG).unwrap();
    assert!(said.is_ok() && !desk.client().look("Form").0);
    let (status, _) = wants(&desk, Want::Status).recv_timeout(LONG).unwrap();
    has(&status.unwrap(), "updating: ");
    std::thread::sleep(soon() * 3);
    assert!(desk.client().look("Form").0, "its time is up");
    // The first one's end doesn't open what the second one closed.
    let (said, _second) = leave(&desk).recv_timeout(LONG).unwrap();
    assert!(said.is_ok());
    drop(first);
    std::thread::sleep(soon() / 3);
    assert!(!desk.client().look("Form").0);
}

/// Better not to end than to end and forget it.
#[test]
fn a_stop_that_cannot_be_noted_keeps_it_from_leaving() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.host.stop();
    std::fs::remove_file(&desk.note).unwrap();
    std::fs::create_dir(&desk.note).unwrap();
    for want in [Want::Leave, Want::Quit] {
        let said = wants(&desk, want).recv_timeout(LONG).unwrap().0;
        has(&said.unwrap_err(), "can't be noted");
    }
    std::fs::remove_dir(&desk.note).unwrap();
}

/// The yes was to what was stopped before.
#[test]
fn a_stop_while_the_person_is_asked_holds() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.host.stop();
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.away.store(true, Ordering::SeqCst);
    let says = wants(&desk, Want::Resume);
    let end = Instant::now() + LONG;
    while desk.person.confirms.lock().unwrap().is_empty() {
        assert!(Instant::now() < end, "nothing was asked");
        std::thread::sleep(Duration::from_millis(1));
    }
    desk.host.stop();
    desk.person.away.store(false, Ordering::SeqCst);
    assert_eq!(says.recv_timeout(LONG).unwrap().0, Err("it was stopped again meanwhile".into()));
    assert!(desk.host.is_stopped() && desk.note.exists());
}
