//! What the record of who is in front makes of the system's reports.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::time::Duration;

use engine::hands::{Moment, Ticket};
use engine::record::{Front, FrontRecord, SETTLES, TOUCHED, WAKES, Who};

const THEIRS: u64 = 99;
const OURS: u64 = 1;
const THIRD: u64 = 5;
const AWAY: Duration = Duration::from_secs(60);
const JUST_NOW: Duration = Duration::from_millis(100);
const BY: Ticket = Ticket(7);

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

fn says(record: &FrontRecord, app: u64, by: Who, theirs: u64) {
    let Front { app: now, by: who, theirs: whose, .. } = record.front();
    assert_eq!((now, who, whose), (Some(app), by, Some(theirs)));
}

/// The person's app in front, and ours asked for.
fn borrowing() -> FrontRecord {
    let mut record = FrontRecord::default();
    assert_eq!(record.came(THEIRS, at(0), AWAY), None);
    record.borrowing(OURS, BY);
    record
}

/// The same, given back at 1000 and reported to be back at 1010.
fn returned() -> FrontRecord {
    let mut record = borrowing();
    assert_eq!(record.came(OURS, at(900), AWAY), None);
    assert_eq!(record.giving_back(at(1000)), Some(THEIRS));
    assert_eq!(record.came(THEIRS, at(1010), AWAY), None);
    record
}

#[test]
fn nothing_is_known_until_the_system_says_it() {
    let mut record = FrontRecord::default();
    assert_eq!(record.front(), Front::default());
    assert_eq!(record.giving_back(at(1)), None);
    // Who brought what was there already, nobody can say.
    assert_eq!(record.came(THEIRS, at(5), JUST_NOW), None);
    says(&record, THEIRS, Who::Unknown, THEIRS);
    assert_eq!(record.front().since, at(5));
}

#[test]
fn it_says_who_brought_an_app_and_that_app_is_the_persons() {
    let mut record = FrontRecord::default();
    let _ = record.came(THEIRS, at(0), AWAY);
    assert_eq!(record.came(THIRD, at(10), TOUCHED / 2), None);
    says(&record, THIRD, Who::Person, THIRD);
    assert_eq!(record.came(THEIRS, at(20), TOUCHED), None);
    says(&record, THEIRS, Who::Itself, THEIRS);
    // Said again, it hasn't come again.
    assert_eq!(record.came(THEIRS, at(30), JUST_NOW), None);
    assert_eq!(record.front().since, at(20));
}

#[test]
fn asking_for_the_front_to_go_back_does_not_make_it_so() {
    let mut record = borrowing();
    says(&record, THEIRS, Who::Unknown, THEIRS);
    let _ = record.came(OURS, at(900), AWAY);
    says(&record, OURS, Who::Us(BY), THEIRS);
    assert_eq!(record.giving_back(at(1000)), Some(THEIRS));
    says(&record, OURS, Who::Us(BY), THEIRS);
    // Asked again, it says the same: the first time may have been lost.
    assert_eq!(record.giving_back(at(1100)), Some(THEIRS));
    let _ = record.came(THEIRS, at(1110), JUST_NOW);
    says(&record, THEIRS, Who::Us(BY), THEIRS);
    assert_eq!(record.giving_back(at(1200)), None, "it is back");
}

#[test]
fn an_app_borrowed_for_is_never_taken_for_the_persons_though_it_comes_late() {
    // Its report comes only after the front was to go back.
    let mut record = borrowing();
    assert_eq!(record.giving_back(at(1000)), Some(THEIRS));
    assert_eq!(record.came(OURS, at(1200), JUST_NOW), Some(THEIRS));
    says(&record, OURS, Who::Us(BY), THEIRS);
    let _ = record.came(THEIRS, at(1210), AWAY);
    says(&record, THEIRS, Who::Us(BY), THEIRS);
}

#[test]
fn an_app_we_gave_up_on_is_ours_when_it_wakes_whatever_the_person_does() {
    let mut record = borrowing();
    assert_eq!(record.giving_back(at(300)), Some(THEIRS));
    // Asked again, as when the front isn't seen to go back.
    assert_eq!(record.giving_back(at(400)), None);
    let woke = 300 + WAKES.as_millis() as u64;
    assert_eq!(record.came(OURS, at(woke), JUST_NOW), Some(THEIRS));
    says(&record, OURS, Who::Us(BY), THEIRS);
    let _ = record.came(THEIRS, at(woke + 10), JUST_NOW);
    says(&record, THEIRS, Who::Us(BY), THEIRS);
    // It came, so that is over. If they go there now, they mean it.
    assert_eq!(record.came(OURS, at(woke + 600), JUST_NOW), None);
    says(&record, OURS, Who::Person, OURS);
}

#[test]
fn an_app_we_gave_up_on_is_still_ours_after_another_was_borrowed_or_reports_were_missed() {
    let mut record = borrowing();
    let _ = record.giving_back(at(300));
    record.borrowing(THIRD, Ticket(8));
    let _ = record.came(THIRD, at(500), JUST_NOW);
    assert_eq!(record.came(OURS, at(600), JUST_NOW), Some(THEIRS));
    says(&record, OURS, Who::Us(BY), THEIRS);

    let mut record = borrowing();
    let _ = record.giving_back(at(300));
    record.missed(at(400));
    let _ = record.came(THIRD, at(410), AWAY);
    assert_eq!(record.came(OURS, at(1700), JUST_NOW), Some(THIRD));
    says(&record, OURS, Who::Us(BY), THIRD);
}

#[test]
fn an_app_that_answers_and_did_not_come_is_the_persons_to_go_to() {
    let mut record = borrowing();
    // What it answers while it is borrowed says nothing: it may only be on its way.
    record.answered(OURS, at(100));
    let _ = record.giving_back(at(300));
    record.answered(OURS, at(2000));
    // Said again later, that gives it no more time.
    record.answered(OURS, at(2400));
    let mut soon = record.clone();
    assert_eq!(soon.came(OURS, at(2000) + SETTLES, JUST_NOW), Some(THEIRS), "its report may be late");
    assert_eq!(record.came(OURS, at(2001) + SETTLES, JUST_NOW), None);
    says(&record, OURS, Who::Person, OURS);
}

#[test]
fn an_app_we_gave_up_on_is_not_ours_for_ever() {
    let mut record = borrowing();
    let _ = record.giving_back(at(300));
    assert_eq!(record.came(OURS, at(301) + WAKES, JUST_NOW), None);
    says(&record, OURS, Who::Person, OURS);
}

#[test]
fn an_app_that_comes_again_goes_back_once() {
    let mut record = returned();
    let settled = 1000 + SETTLES.as_millis() as u64;
    assert_eq!(record.came(OURS, at(settled), AWAY), Some(THEIRS), "still our doing");
    says(&record, OURS, Who::Us(BY), THEIRS);
    let _ = record.came(THEIRS, at(settled + 10), AWAY);
    assert_eq!(record.came(OURS, at(9000), AWAY), Some(THEIRS), "by itself, and back once");
    says(&record, OURS, Who::Itself, THEIRS);
    let _ = record.came(THEIRS, at(9010), AWAY);
    says(&record, THEIRS, Who::Us(BY), THEIRS);
    assert_eq!(record.came(OURS, at(9100), AWAY), None, "it insists");
    says(&record, OURS, Who::Itself, OURS);
}

#[test]
fn an_app_the_person_goes_to_afterwards_is_theirs() {
    let mut record = returned();
    assert_eq!(record.came(OURS, at(9000), JUST_NOW), None);
    says(&record, OURS, Who::Person, OURS);
    assert_eq!(record.giving_back(at(9100)), None);
}

#[test]
fn an_app_the_person_goes_to_meanwhile_gets_the_front() {
    let mut record = borrowing();
    let _ = record.came(OURS, at(900), AWAY);
    assert_eq!(record.came(THIRD, at(950), JUST_NOW), None);
    says(&record, THIRD, Who::Person, THIRD);
    assert_eq!(record.giving_back(at(1000)), Some(THIRD));
    // Ours is only now noticed: still not theirs.
    assert_eq!(record.came(OURS, at(1010), JUST_NOW), Some(THIRD));
}

#[test]
fn what_is_the_persons_already_is_not_borrowed() {
    let mut record = FrontRecord::default();
    let _ = record.came(OURS, at(0), AWAY);
    record.borrowing(OURS, BY);
    assert_eq!(record.giving_back(at(100)), None);
    says(&record, OURS, Who::Unknown, OURS);
}

#[test]
fn after_reports_may_have_been_missed_nothing_is_taken_back() {
    let mut record = borrowing();
    let _ = record.came(OURS, at(900), AWAY);
    record.missed(at(950));
    assert_eq!(record.front(), Front { since: at(950), ..Front::default() });
    assert_eq!(record.giving_back(at(1000)), None);
    assert_eq!(record.came(OURS, at(1010), AWAY), None);
    says(&record, OURS, Who::Unknown, OURS);
}
