//! The person clicks an app just before another one arrives in front.

use std::time::Duration;

use engine::hands::{Moment, Ticket};
use engine::record::{FrontRecord, SETTLES, Who};

const THEIRS: u64 = 99;
const LENT: u64 = 1;
const CLICKED: u64 = 5;
const AWAY: Duration = Duration::from_secs(60);

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

/// The front was lent at 100 and is asked back at 190.
fn on_the_way_back() -> FrontRecord {
    let mut record = FrontRecord::default();
    assert_eq!(record.came(THEIRS, at(0), AWAY), None);
    record.borrowing(LENT, Ticket(7));
    assert_eq!(record.came(LENT, at(100), AWAY), None);
    assert_eq!(record.giving_back(at(190)), Some(THEIRS));
    record
}

/// The other one was clicked at 200 and comes at 230. Whose the front is then, and what is asked for.
fn comes(record: &mut FrontRecord) -> (Option<u64>, Option<u64>) {
    let back = record.came(CLICKED, at(230), Duration::from_millis(30));
    (back, record.front().theirs)
}

const STAYS: (Option<u64>, Option<u64>) = (None, Some(CLICKED));
const GOES_BACK: (Option<u64>, Option<u64>) = (Some(THEIRS), Some(THEIRS));

#[test]
fn a_click_before_theirs_came_by_our_request_counts() {
    let mut record = on_the_way_back();
    record.behind(CLICKED, Ticket(5), at(0) + SETTLES);
    let _ = record.came(THEIRS, at(210), AWAY);
    assert_eq!(record.front().by, Who::Us(Ticket(7)));
    assert_eq!(comes(&mut record), STAYS);
}

#[test]
fn a_click_that_may_have_brought_the_last_app_doesnt_count_again() {
    // They called theirs themselves.
    let mut record = on_the_way_back();
    record.behind(CLICKED, Ticket(5), at(0) + SETTLES);
    let _ = record.came(4, at(205), AWAY);
    let _ = record.came(THEIRS, at(210), Duration::from_millis(10));
    assert_eq!(record.front().by, Who::Person);
    assert_eq!(comes(&mut record), GOES_BACK);
    // After sleep nobody knows who brought it.
    let mut record = FrontRecord::default();
    let _ = record.came(THEIRS, at(0), AWAY);
    record.behind(CLICKED, Ticket(5), at(0) + SETTLES);
    record.missed(at(205));
    let _ = record.came(THEIRS, at(210), Duration::from_millis(10));
    assert_eq!(record.front().by, Who::Unknown);
    assert_eq!(comes(&mut record), GOES_BACK);
}

/// One that was asked to come and didn't can still do so late, whatever they clicked.
#[test]
fn an_app_that_was_asked_for_goes_back_once_all_the_same() {
    let mut record = FrontRecord::default();
    let _ = record.came(THEIRS, at(0), AWAY);
    record.borrowing(CLICKED, Ticket(5));
    let _ = record.giving_back(at(50));
    record.borrowing(LENT, Ticket(7));
    let _ = record.came(LENT, at(100), AWAY);
    assert_eq!(record.giving_back(at(190)), Some(THEIRS));
    let _ = record.came(THEIRS, at(210), AWAY);
    assert_eq!(record.front().by, Who::Us(Ticket(7)));
    assert_eq!(comes(&mut record), GOES_BACK);
}
