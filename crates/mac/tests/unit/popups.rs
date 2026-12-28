use super::*;

#[test]
fn what_cant_be_read_is_no_other_option() {
    let (free, team) = ("Free".to_owned(), "Team".to_owned());
    assert!(is_another(Some(&free), Some(team.clone())));
    assert!(!is_another(Some(&free), Some(free.clone())));
    assert!(!is_another(Some(&free), None) && !is_another(None, Some(team)));
}
