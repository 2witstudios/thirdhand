//! An app that hung as it was asked to come forward, and does so once it wakes, while something else is done in it.

use std::time::Duration;

use engine::hands::{Moment, Ticket};
use engine::record::{FrontRecord, SETTLES, STARTS, WAKES};

const THEIRS: u64 = 99;
const OURS: u64 = 1;
const OTHER: u64 = 5;
const AWAY: Duration = Duration::from_secs(60);
const JUST_NOW: Duration = Duration::from_millis(100);
/// How long a platform can take to tell of it.
const LATE: Duration = Duration::from_secs(5);

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

/// Asked for, given up on at 300, and awake at 2000 if it wakes.
fn asked(wakes: bool) -> FrontRecord {
    let mut record = FrontRecord::default();
    assert_eq!(record.came(THEIRS, at(0), AWAY), None);
    record.borrowing(OURS, Ticket(7));
    assert_eq!(record.giving_back(at(300)), Some(THEIRS));
    if wakes {
        record.answered(OURS, at(2000));
    }
    record
}

/// The person clicked just before it came. What was done in it since says nothing of whether they meant it.
#[test]
fn what_is_done_as_it_wakes_does_not_make_it_the_persons() {
    for within in [SETTLES, STARTS, LATE] {
        let mut record = asked(true);
        record.behind(OURS, Ticket(8), at(2010) + within);
        let mut later = record.clone();
        assert_eq!(record.came(OURS, at(2100), JUST_NOW), Some(THEIRS), "{within:?}");
        // By then it would have come, so they called it.
        assert_eq!(later.came(OURS, at(2751), JUST_NOW), None, "{within:?}");
    }
}

/// However much is done in it, the time in which it can come late isn't longer for that.
#[test]
fn an_agent_that_goes_on_in_it_gives_it_no_more_time() {
    let mut record = asked(true);
    for ms in [2010, 2500, 3000, 3500] {
        record.behind(OURS, Ticket(8), at(ms) + SETTLES);
        let mut now = record.clone();
        let back = (ms < 2700).then_some(THEIRS);
        assert_eq!(now.came(OURS, at(ms + 100), JUST_NOW), back, "{ms}");
    }
}

/// Something was done in it for longer than a minute after we gave up on it, and it answers only then, or never.
#[test]
fn it_ends_as_it_does_without_that() {
    let long = WAKES + LATE;
    for (answers, comes, back) in
        [(None, 60_300, true), (None, 60_301, false), (Some(4000), 4750, true), (Some(4000), 4751, false)]
    {
        let mut record = asked(false);
        record.behind(OURS, Ticket(8), at(300) + long);
        if let Some(ms) = answers {
            record.answered(OURS, at(ms));
        }
        assert_eq!(record.came(OURS, at(comes), JUST_NOW), back.then_some(THEIRS), "{answers:?} {comes}");
    }
}

/// The front is lent to another app meanwhile, and that one is given back.
#[test]
fn it_does_not_stand_in_the_way_of_another() {
    let mut record = asked(true);
    record.borrowing(OTHER, Ticket(8));
    record.behind(OURS, Ticket(9), at(2010) + SETTLES);
    assert_eq!(record.came(OTHER, at(2020), AWAY), None);
    assert_eq!(record.giving_back(at(2100)), Some(THEIRS));
    // Also once that was tried before.
    let mut record = asked(true);
    record.borrowing(OTHER, Ticket(8));
    let _ = record.giving_back(at(2005));
    record.behind(OURS, Ticket(9), at(2010) + SETTLES);
    assert_eq!(record.came(OTHER, at(2020), AWAY), Some(THEIRS));
    assert_eq!(record.giving_back(at(2100)), Some(THEIRS));
}
