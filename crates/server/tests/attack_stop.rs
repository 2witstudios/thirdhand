//! What can get between the person and their yes to go on.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::BufReader;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{Desk, LONG};
use hands::fake::apps;
use server::link::{self, Want};

/// What it says to `resume` when this happens while the person is asked, who then says yes, or no.
fn resumes_after(yes: bool, meanwhile: impl Fn(&Desk)) -> Result<String, String> {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.host.stop();
    desk.person.yes.store(yes, Ordering::SeqCst);
    desk.person.away.store(true, Ordering::SeqCst);
    let (from, mut to, _) = desk.connect(None);
    let says = std::thread::spawn(move || link::ask(Want::Resume, &mut BufReader::new(from), &mut to));
    let end = Instant::now() + LONG;
    while desk.person.confirms.lock().unwrap().is_empty() {
        assert!(Instant::now() < end, "nothing was asked");
        std::thread::sleep(Duration::from_millis(1));
    }
    meanwhile(&desk);
    desk.person.away.store(false, Ordering::SeqCst);
    says.join().unwrap()
}

/// The platform looks whenever anything changed beside the note, and the note is there all the while. That is no new
/// stop, or any file written there takes the person's yes away.
#[test]
fn looking_at_the_same_note_does_not_undo_a_yes() {
    assert_eq!(resumes_after(true, |desk| desk.host.look_at_note()), Ok("resumed".into()));
}

/// Another copy's stop writes the note that is there already, which the platform needn't hear of.
#[test]
fn a_stop_from_another_copy_while_the_person_is_asked_holds() {
    let said = resumes_after(true, |desk| {
        std::thread::sleep(Duration::from_millis(20));
        assert!(Desk::host(&desk.fake, &desk.person, &desk.note).stop());
    });
    assert_eq!(said, Err("it was stopped again meanwhile".into()));
}

/// They let agents go on in the window, another copy stops this one just then, and the question is still open: their no to it
/// finds the new stop.
#[test]
fn a_no_after_a_stop_from_another_copy_says_that_it_is_stopped() {
    let said = resumes_after(false, |desk| {
        desk.host.go_on().unwrap();
        std::fs::write(&desk.note, "").unwrap();
    });
    assert_eq!(said, Err("nobody allowed it, so it stays stopped".into()));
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
