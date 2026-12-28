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

/// What was in use at each read, how many tabs there were, which one was up, and whether a page asked something: whether something is gone by it.
fn seen(reads: &[(i32, usize, Option<u64>, bool)]) -> Vec<bool> {
    let mut ours = Ours::default();
    let saw = |(window, tabs, up): (i32, usize, Option<u64>)| Saw {
        window: El::app(window),
        tabs,
        up: up.map(Id),
        windows: 1,
    };
    reads.iter().map(|&(window, tabs, up, asks)| ours.shows_less(saw((window, tabs, up)), asks)).collect()
}

#[test]
fn a_tab_that_closes_by_the_answer_to_its_question_is_noticed() {
    // The question is a window of its own, or the browser names no tabs while it is open.
    let shuts = [(7, 2, Some(2), false), (8, 0, None, true), (7, 1, Some(1), false)];
    assert_eq!(seen(&shuts), [false, false, true]);
    let shuts = [(7, 2, Some(2), false), (7, 0, None, true), (7, 1, Some(1), false)];
    assert_eq!(seen(&shuts), [false, false, true]);
    // It stays, so nothing is gone.
    let stays = [(7, 2, Some(2), false), (7, 0, None, true), (8, 0, None, true), (7, 2, Some(2), false)];
    assert_eq!(seen(&stays), [false; 4]);
    // The page opened another tab with the answer.
    let another = [(7, 2, Some(2), false), (8, 0, None, true), (7, 2, Some(3), false)];
    assert_eq!(seen(&another), [false, false, true]);
    // Without a question no tabs at all is one less, as in Safari with one page left.
    assert_eq!(
        seen(&[(7, 2, Some(2), false), (7, 0, None, false), (7, 0, None, false)]),
        [false, true, false]
    );
}
