use std::time::Duration;

use super::*;

#[test]
fn what_cant_be_read_is_no_other_option() {
    let (free, team) = ("Free".to_owned(), "Team".to_owned());
    assert!(is_another(Some(&free), Some(&team)));
    assert!(!is_another(Some(&free), Some(&free)));
    assert!(!is_another(Some(&free), None) && !is_another(None, Some(&team)));
}

#[test]
fn a_part_of_a_list_is_never_taken_for_all_of_it() {
    let ask = |says: [Result<&str, Lost>; 3]| named(vec![0, 1, 2], |i| says[*i].map(str::to_owned));
    assert_eq!(ask([Ok("Free"), Ok("Team"), Ok("Firm")]), Some(vec![0, 1, 2]));
    // A line between two options has no name, and that is an answer.
    assert_eq!(ask([Ok("Free"), Ok(""), Ok("Firm")]), Some(vec![0, 2]));
    assert_eq!(ask([Ok("Free"), Err(Lost::Nothing), Ok("Firm")]), Some(vec![0, 2]));
    for lost in [Lost::Late, Lost::Gone, Lost::Unclear, Lost::Refused] {
        assert_eq!(ask([Ok("Free"), Err(lost), Ok("Firm")]), None, "{lost:?}");
    }
}

#[test]
fn their_keys_count_from_before_a_list_can_be_seen() {
    let at = |ms| Moment(Duration::from_millis(ms));
    // Of the time before the last look, but never of that before it was asked for.
    assert_eq!(earliest(at(500), at(300)), at(400));
    assert_eq!(
        [earliest(at(350), at(300)), earliest(at(300), at(300)), earliest(at(20), at(0))],
        [at(300), at(300), at(0)]
    );
}

#[test]
fn a_list_they_chose_in_before_it_was_seen_is_told_and_goes_on_being_looked_for() {
    let seen = Some(Moment(Duration::from_millis(62)));
    assert!(is_unseen(None, true));
    // One that was seen is told by that, and nothing chosen says nothing.
    assert!(!is_unseen(seen, true) && !is_unseen(None, false) && !is_unseen(seen, false));
}
