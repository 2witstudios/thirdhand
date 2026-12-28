//! How long a question stands in the platform's window: a minute, and longer while the person is at it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::BufReader;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use common::asking::{NOTHING, hasty, risky};
use common::{Desk, has, read};
use server::link::{self, Want};

/// In place of the minute.
const SHORT: Duration = Duration::from_millis(300);

/// A question nobody answers yet, with the person's focus in it or not, and since when it is there.
fn asked(reached: bool) -> (Desk, common::Client, u64, Instant) {
    let desk = hasty(300, 300);
    desk.person.away.store(true, SeqCst);
    desk.person.yes.store(true, SeqCst);
    desk.person.reached.store(reached, SeqCst);
    let mut c = desk.client();
    let id = c.post_act("Form", risky());
    while desk.person.asked.lock().unwrap().is_empty() {
        std::thread::sleep(Duration::from_millis(1));
    }
    (desk, c, id, Instant::now())
}

/// How long it stood until it ended without an answer.
fn ends(desk: &Desk, mut c: common::Client, id: u64, from: Instant) -> Duration {
    let (ok, text) = read(&c.answer(id));
    assert!(!ok && desk.record().is_empty(), "{text}");
    has(&text, NOTHING);
    from.elapsed()
}

#[test]
fn the_time_does_not_run_out_while_the_person_is_at_it() {
    let (desk, mut c, id, from) = asked(true);
    std::thread::sleep(SHORT * 2);
    desk.person.away.store(false, SeqCst);
    let (ok, text) = read(&c.answer(id));
    assert!(ok && from.elapsed() > SHORT, "{text}");
}

#[test]
fn it_ends_a_minute_after_the_focus_has_gone_again() {
    let (desk, c, id, _) = asked(false);
    std::thread::sleep(SHORT / 2);
    desk.person.reached.store(true, SeqCst);
    std::thread::sleep(SHORT);
    desk.person.reached.store(false, SeqCst);
    let after = ends(&desk, c, id, Instant::now());
    assert!(after > SHORT * 9 / 10 && after < SHORT * 3, "{after:?}");
}

#[test]
fn five_minutes_are_the_most_in_all() {
    let (desk, c, id, from) = asked(true);
    let stood = ends(&desk, c, id, from);
    assert!(stood > SHORT * 9 / 2 && stood < SHORT * 7, "{stood:?}");
}

#[test]
fn whoever_comes_to_it_once_it_is_over_comes_too_late() {
    let (desk, c, id, from) = asked(false);
    desk.person.late.store(true, SeqCst);
    let stood = ends(&desk, c, id, from);
    assert!(stood < SHORT * 3, "{stood:?}");
}

#[test]
fn a_stop_ends_it_at_once_all_the_same() {
    let (desk, mut c, id, from) = asked(true);
    desk.host.stop();
    has(&read(&c.answer(id)).1, "Stopped by the person");
    assert!(from.elapsed() < SHORT, "{:?}", from.elapsed());
}

#[test]
fn a_question_about_thirdhand_itself_waits_as_long() {
    let desk = hasty(300, 300);
    desk.host.stop();
    desk.person.away.store(true, SeqCst);
    desk.person.yes.store(true, SeqCst);
    desk.person.reached.store(true, SeqCst);
    let person = Arc::clone(&desk.person);
    let comes = std::thread::spawn(move || {
        std::thread::sleep(SHORT * 2);
        person.away.store(false, SeqCst);
    });
    let (from, mut to, _) = desk.connect(None);
    assert_eq!(link::ask(Want::Resume, &mut BufReader::new(from), &mut to), Ok("resumed".into()));
    comes.join().unwrap();
    assert!(!desk.host.is_stopped());
}

/// Another window was up all the time. The next question is asked like the first.
#[test]
fn an_agent_hears_that_its_question_was_never_shown_also_once_the_time_is_up() {
    let (desk, mut c, id, _) = asked(false);
    desk.person.unseen.store(true, SeqCst);
    let (ok, text) = read(&c.answer(id));
    assert!(!ok && desk.record().is_empty());
    has(&text, "It was never shown. Without their yes this isn't done.");
    desk.person.unseen.store(false, SeqCst);
    desk.person.away.store(false, SeqCst);
    let id = c.post_act("Form", risky());
    assert!(read(&c.answer(id)).0);
    assert_eq!(desk.person.asked.lock().unwrap().len(), 2);
}
