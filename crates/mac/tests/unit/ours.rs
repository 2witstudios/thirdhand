use super::*;

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

#[test]
fn a_window_is_ours_only_if_it_opened_during_our_step_and_they_did_nothing_there() {
    let step = |theirs| Step { from: at(10_000), to: at(10_600), theirs };
    // When it opened, when they last did something, whether they were in the app as the step began and as the window opened.
    for (opened, touched, before, then, ours) in [
        (10_300, 1_000, false, false, true),
        (10_600, 1_000, true, true, true),
        // Before it, and after it was over.
        (9_990, 1_000, false, false, false),
        (10_601, 1_000, false, false, false),
        // They did something in it, during the step or so shortly before that the window can still come of it.
        (10_300, 10_200, true, true, false),
        (10_300, 10_200, false, true, false),
        (10_300, 10_200, true, false, false),
        (10_300, 9_500, true, true, false),
        // What they do in another app is nothing to this one.
        (10_300, 10_200, false, false, true),
    ] {
        assert_eq!(
            of_it(step(before), at(opened), at(touched), then),
            ours,
            "{opened} {touched} {before} {then}"
        );
    }
}
