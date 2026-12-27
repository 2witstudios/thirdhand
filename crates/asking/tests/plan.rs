//! What a card with a whole plan may hold, to the letter of PurePoint's contract.
#![allow(clippy::unwrap_used)]

use asking::{Question, plan_fits};

fn lines(n: usize, long: usize) -> Vec<String> {
    vec!["ä".repeat(long); n]
}

#[test]
fn a_card_holds_a_hundred_lines_and_no_empty_one() {
    for (fits, plan) in [
        (true, lines(1, 1)),
        (true, lines(100, 80)),
        (true, lines(26, 300)),
        (false, vec![]),
        (false, lines(101, 1)),
        (false, lines(1, 301)),
        // Each is short enough, and all of them are 8001 characters.
        (false, [lines(99, 80), lines(1, 81)].concat()),
        (false, lines(1, 0)),
        (false, vec!["One".to_owned(), " ".to_owned()]),
    ] {
        assert_eq!(plan_fits(&plan), fits, "{} lines", plan.len());
        assert_eq!(Question::plan("Do it?", "Shop", &plan).is_some(), fits);
    }
    assert_eq!(Question::plan(&"a".repeat(301), "Shop", &lines(1, 1)), None);
    // What can't be seen is no line, and none can begin another one.
    assert_eq!(Question::plan("Do it?", "Shop", &["\u{200b}\u{202e}".to_owned()]), None);
    let sly = Question::plan("Do it?", "Shop", &["One\nTwo".to_owned()]);
    assert_eq!(sly, Question::plan("Do it?", "Shop", &["One Two".to_owned()]));
}
