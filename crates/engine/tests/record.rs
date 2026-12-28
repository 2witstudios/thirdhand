//! What the record of who is in front makes of the system's reports.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::time::Duration;

use engine::hands::{Moment, Ticket};
use engine::record::{Front, FrontRecord, SETTLES, STARTS, TOUCHED, WAKES, Who};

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

/// Something was done to ours from behind at 1000, and the person has theirs.
fn stirred() -> FrontRecord {
    let mut record = FrontRecord::default();
    assert_eq!(record.came(THEIRS, at(0), AWAY), None);
    record.behind(OURS, BY, at(1000) + SETTLES);
    record
}

#[test]
fn an_app_that_comes_because_of_what_was_done_to_it_goes_back() {
    let mut record = stirred();
    assert_eq!(record.came(OURS, at(1000) + SETTLES, AWAY), Some(THEIRS));
    says(&record, OURS, Who::Us(BY), THEIRS);
    let _ = record.came(THEIRS, at(1760), AWAY);
    says(&record, THEIRS, Who::Us(BY), THEIRS);
    // Once more within the time it is still our doing, and later its own.
    let mut later = record.clone();
    assert_eq!(record.came(OURS, at(1900), AWAY), Some(THEIRS));
    assert_eq!(later.came(OURS, at(2600), AWAY), None);
    says(&later, OURS, Who::Itself, OURS);
}

#[test]
fn an_app_the_person_calls_or_that_takes_longer_stays() {
    for (when, called, by) in [(1100, JUST_NOW, Who::Person), (1751, AWAY, Who::Itself)] {
        let mut record = stirred();
        assert_eq!(record.came(OURS, at(when), called), None);
        says(&record, OURS, by, OURS);
        assert_eq!(record.giving_back(at(when + 10)), None);
    }
    // It was theirs when something was done to it.
    let mut record = stirred();
    record.behind(THEIRS, BY, at(9000));
    let _ = record.came(THIRD, at(1010), JUST_NOW);
    assert_eq!(record.came(THEIRS, at(1020), AWAY), None);
    says(&record, THEIRS, Who::Itself, THEIRS);
}

#[test]
fn what_is_done_from_behind_takes_nothing_from_a_borrowing() {
    // To another app, while ours is in front: that one is given back.
    let mut record = borrowing();
    let _ = record.came(OURS, at(900), AWAY);
    record.behind(THIRD, Ticket(8), at(2000));
    // And to ours, which is ours for longer than that.
    record.behind(OURS, Ticket(9), at(901));
    assert_eq!(record.giving_back(at(1000)), Some(THEIRS));
    let _ = record.came(THEIRS, at(1010), AWAY);
    assert_eq!(record.giving_back(at(1020)), None);
    // One that hangs and was given up on is ours even if the person calls it.
    let mut record = borrowing();
    let _ = record.giving_back(at(300));
    record.behind(OURS, Ticket(9), at(900));
    assert_eq!(record.came(OURS, at(800), JUST_NOW), Some(THEIRS));
    // An answer to what was done says nothing of when it comes.
    let mut record = FrontRecord::default();
    let _ = record.came(THEIRS, at(0), AWAY);
    record.behind(OURS, BY, at(0) + STARTS);
    record.answered(OURS, at(10));
    assert_eq!(record.came(OURS, at(2900), AWAY), Some(THEIRS));
}

#[test]
fn an_app_the_person_comes_back_to_while_it_is_borrowed_is_theirs() {
    let mut record = borrowing();
    let _ = record.came(OURS, at(900), JUST_NOW);
    says(&record, OURS, Who::Us(BY), THEIRS);
    let _ = record.came(THEIRS, at(950), JUST_NOW);
    // One click is for one app: this one was for theirs, and ours is there once more by itself.
    let mut once = record.clone();
    assert_eq!(once.came(OURS, at(990), JUST_NOW), None);
    says(&once, OURS, Who::Us(BY), THEIRS);
    assert_eq!(record.came(OURS, at(1090), JUST_NOW), None);
    says(&record, OURS, Who::Person, OURS);
    assert_eq!(record.giving_back(at(1100)), None);
}

#[test]
fn a_question_of_the_system_changes_nothing_of_whose_the_front_is() {
    let mut record = borrowing();
    let _ = record.came(OURS, at(900), AWAY);
    for when in [910, 920] {
        record.system(at(when));
        let Front { app, since, theirs, .. } = record.front();
        assert_eq!((app, since, theirs), (None, at(910), Some(THEIRS)));
    }
    let asked = record.clone();
    // They click it away, and the app is there again: as before.
    assert_eq!(record.came(OURS, at(5000), JUST_NOW), None);
    says(&record, OURS, Who::Us(BY), THEIRS);
    assert_eq!(record.giving_back(at(5010)), Some(THEIRS));
    // The same if it was to be given back meanwhile, however long that takes.
    let mut record = asked.clone();
    assert_eq!(record.giving_back(at(1000)), Some(THEIRS));
    assert_eq!(record.came(OURS, at(5000), JUST_NOW), Some(THEIRS));
    let _ = record.came(THEIRS, at(5010), AWAY);
    says(&record, THEIRS, Who::Us(BY), THEIRS);
    // Or another app comes, which they called.
    let mut record = asked;
    assert_eq!(record.came(THIRD, at(5000), JUST_NOW), None);
    says(&record, THIRD, Who::Person, THIRD);
}

#[test]
fn what_the_system_puts_in_place_of_an_app_of_ours_is_not_the_persons() {
    let mut record = borrowing();
    let _ = record.came(OURS, at(900), AWAY);
    record.ended(OURS, at(950));
    // Some systems tell it twice.
    record.ended(OURS, at(951));
    assert_eq!((record.front().app, record.front().theirs), (None, Some(THEIRS)));
    let (mut called, mut same) = (record.clone(), record.clone());
    assert_eq!(record.came(THIRD, at(960), AWAY), Some(THEIRS));
    says(&record, THIRD, Who::Itself, THEIRS);
    let _ = record.came(THEIRS, at(970), AWAY);
    says(&record, THEIRS, Who::Us(BY), THEIRS);
    // Only the next one.
    assert_eq!(record.came(THIRD, at(980), AWAY), None);
    assert_eq!(called.came(THIRD, at(960), JUST_NOW), None);
    says(&called, THIRD, Who::Person, THIRD);
    assert_eq!(same.came(THEIRS, at(960), AWAY), None);
    says(&same, THEIRS, Who::Itself, THEIRS);
}

#[test]
fn the_persons_own_app_can_end_as_well() {
    // In front: what comes next is as at the start.
    let mut record = FrontRecord::default();
    let _ = record.came(THEIRS, at(0), AWAY);
    record.ended(THEIRS, at(10));
    assert_eq!(record.front(), Front { since: at(10), ..Front::default() });
    assert_eq!(record.came(THIRD, at(20), AWAY), None);
    says(&record, THIRD, Who::Unknown, THIRD);
    // While ours is in front there is nobody to give it back to, so ours is theirs from then on.
    let mut record = borrowing();
    let _ = record.came(OURS, at(900), AWAY);
    record.ended(THEIRS, at(950));
    assert_eq!(record.giving_back(at(1000)), Some(OURS));
    says(&record, OURS, Who::Us(BY), OURS);
}

#[test]
fn an_app_that_came_by_our_doing_and_that_the_person_went_on_in_is_theirs() {
    // Something was done to it from behind, or it was lent the front.
    for lent in [false, true] {
        let mut record = FrontRecord::default();
        let _ = record.came(THEIRS, at(0), AWAY);
        if lent {
            record.borrowing(OURS, BY);
        } else {
            record.behind(OURS, BY, at(1000));
        }
        let back = record.came(OURS, at(900), AWAY);
        if lent {
            // We have it now, and give it back whatever they touch.
            let before = record.front();
            record.kept(OURS);
            assert_eq!(record.front(), before);
        }
        assert_eq!(if lent { record.giving_back(at(910)) } else { back }, Some(THEIRS));
        // Another one is in front: nothing changes.
        let mut other = record.clone();
        let _ = other.came(THIRD, at(950), JUST_NOW);
        let before = other.front();
        other.kept(OURS);
        assert_eq!(other.front(), before);
        assert_eq!(other.came(OURS, at(960), AWAY), Some(THIRD), "it is still our doing");
        // The system doesn't bring theirs back, and they click in the one that is there.
        record.kept(OURS);
        says(&record, OURS, Who::Person, OURS);
        assert_eq!((record.front().since, record.giving_back(at(960))), (at(900), None));
        // If they go back to the other one themselves, that isn't what we had asked for.
        let mut called = record.clone();
        assert_eq!(called.came(THEIRS, at(2000), JUST_NOW), None);
        says(&called, THEIRS, Who::Person, THEIRS);
        // The next lending gives back to it, and the app they left comes by itself.
        record.borrowing(THIRD, Ticket(8));
        assert_eq!(record.came(THIRD, at(2000), AWAY), None);
        assert_eq!(record.giving_back(at(2100)), Some(OURS));
        assert_eq!(record.came(OURS, at(2110), AWAY), None);
        says(&record, OURS, Who::Us(Ticket(8)), OURS);
        assert_eq!(record.came(THEIRS, at(3500), AWAY), None);
        says(&record, THEIRS, Who::Itself, THEIRS);
    }
}

/// They click on it while the front is on its way back, at 1005. That is before the last change, so it goes back, and the
/// next one counts.
#[test]
fn a_click_during_the_way_back_counts_the_second_time() {
    for ms in [400, 600, 700] {
        let mut record = returned();
        assert_eq!(record.came(OURS, at(1000 + ms), Duration::from_millis(ms - 5)), Some(THEIRS));
        let _ = record.came(THEIRS, at(1010 + ms), AWAY);
        assert_eq!(record.came(OURS, at(1200 + ms), JUST_NOW), None);
        says(&record, OURS, Who::Person, OURS);
    }
    const { assert!(SETTLES.as_millis() < TOUCHED.as_millis()) };
}
