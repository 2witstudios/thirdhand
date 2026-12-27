//! What can get between the person and their yes to go on.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::BufReader;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{Desk, LONG};
use hands::fake::apps;
use server::link::{self, Want};

/// The platform looks whenever anything changed beside the note, and the note is there all the while. That is no new
/// stop, or any file written there takes the person's yes away.
#[test]
fn looking_at_the_same_note_does_not_undo_a_yes() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.host.stop();
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.away.store(true, Ordering::SeqCst);
    let (from, mut to, _) = desk.connect(None);
    let says = std::thread::spawn(move || link::ask(Want::Resume, &mut BufReader::new(from), &mut to));
    let end = Instant::now() + LONG;
    while desk.person.confirms.lock().unwrap().is_empty() {
        assert!(Instant::now() < end, "nothing was asked");
        std::thread::sleep(Duration::from_millis(1));
    }
    desk.host.look_at_note();
    desk.person.away.store(false, Ordering::SeqCst);
    assert_eq!(says.join().unwrap(), Ok("resumed".into()));
}

/// The platform hears of every write beside the note. If a look writes it too, each look brings the next.
#[test]
fn looking_at_the_note_does_not_write_it() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.host.stop();
    let written = || std::fs::metadata(&desk.note).unwrap().modified().unwrap();
    let before = written();
    std::thread::sleep(Duration::from_millis(20));
    desk.host.look_at_note();
    assert_eq!(written(), before);
}
