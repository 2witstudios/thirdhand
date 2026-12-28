//! Which window what may be a first step goes to, before the agent used anything there.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::time::Duration;

use engine::claims::{Claim, Cursor, ELSEWHERE, InUse, THEIRS};
use engine::hands::Moment;

const A: InUse = InUse::Window(1);

fn at(s: u64) -> Moment {
    Moment(Duration::from_secs(s))
}

/// The agent came at 100 s with windows 1 and 2 open, and saw window 1 at 200 s.
fn came() -> Claim {
    Claim::new(at(100), BTreeSet::from([1, 2]))
}

/// Whether it goes if the person was in window 1 at that time.
fn may(claim: &Claim, shown: Option<u64>, was: Option<u64>) -> bool {
    claim.may_first(A, shown.map(at), |w, since| w != Some(2) && was.is_some_and(|s| at(s) > since))
}

#[test]
fn only_where_it_was_shown_and_the_person_was_not_since() {
    assert!(may(&came(), Some(200), None));
    assert!(may(&came(), Some(200), Some(150)), "long before the look");
    assert!(!may(&came(), Some(200), Some(199)), "theirs can still be on its way");
    assert!(!may(&came(), Some(200), Some(210)));
    assert!(!may(&came(), None, None), "another window, title or tab");
    assert!(!came().may_first(InUse::Unknown, Some(at(200)), |_, _| false));
}

#[test]
fn where_the_agent_used_something_the_old_rule_counts_alone() {
    let mut claim = came();
    claim.used(Some(1), None, at(210));
    // The person came at 220 s, and the agent looked at 230.
    let person = |w: Option<u64>, since| w != Some(2) && at(220) > since;
    assert_eq!(claim.may(A, Cursor::Free, person), Err(THEIRS));
    assert!(!claim.may_first(A, Some(at(230)), person));
}

#[test]
fn it_is_no_use_of_the_window() {
    let claim = came();
    assert!(may(&claim, Some(200), None));
    let nobody = |_: Option<u64>, _| false;
    assert_eq!(claim.may(A, Cursor::Free, nobody), Err(ELSEWHERE), "the next key");
    assert_eq!(
        claim.may(InUse::Window(3), Cursor::Free, nobody),
        Err(ELSEWHERE),
        "in the dialog that it opened"
    );
}

#[test]
fn what_comes_up_under_a_closed_window_gets_none() {
    let mut claim = came();
    claim.used(Some(2), None, at(201));
    claim.closed();
    assert!(!may(&claim, Some(200), None));
    claim.used(Some(2), None, at(202));
    assert!(may(&claim, Some(200), None));
}
