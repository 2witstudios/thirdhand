use super::*;

#[test]
fn what_cant_be_read_is_no_other_option() {
    let (free, team) = ("Free".to_owned(), "Team".to_owned());
    assert!(is_another(Some(&free), Some(team.clone())));
    assert!(!is_another(Some(&free), Some(free.clone())));
    assert!(!is_another(Some(&free), None) && !is_another(None, Some(team)));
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
