use super::*;

/// What each read shows as up, after an agent chose tab 2 while 1 was up: whether that is told as its choice.
fn reads(ups: &[u64]) -> Vec<bool> {
    let (mut chose, mut was) = (Some((Id(2), false)), Some(Id(1)));
    let read = |up: &u64| {
        let is;
        (is, chose) = choice(chose, was, Some(Id(*up)));
        was = Some(Id(*up));
        is
    };
    ups.iter().map(read).collect()
}

#[test]
fn a_tab_that_was_chosen_is_the_agents_until_another_is_up() {
    assert_eq!(reads(&[2, 2]), [true, true]);
    assert_eq!(reads(&[1, 1, 2]), [false, false, true], "the list was late");
    // It opened another and that closed again, so what is up now can be the person's.
    assert_eq!(reads(&[2, 3, 2]), [true, false, false]);
    assert_eq!(reads(&[1, 3, 2]), [false, false, false], "though it was never seen up");
    assert_eq!(choice(None, Some(Id(1)), Some(Id(2))), (false, None));
}
