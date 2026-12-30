use super::risen;

/// The person's windows are 1 and 2, the agent's app is 9 and has the windows 91 and 92. The topmost is first.
#[test]
fn only_a_window_that_rose_is_laid_back() {
    let app = |window: isize| if window > 90 { 9 } else { window as u32 };
    for (what, before, now, laid) in [
        ("it rose over theirs", vec![1, 2, 91], vec![91, 1, 2], vec![(91, 2)]),
        ("it rose over one of them", vec![1, 2, 91], vec![1, 91, 2], vec![(91, 2)]),
        ("they brought up the one right over it", vec![1, 2, 91], vec![2, 1, 91], vec![]),
        ("they brought up one from under it", vec![1, 91, 2], vec![2, 1, 91], vec![]),
        ("the one right over it closed", vec![1, 2, 91], vec![1, 91], vec![]),
        ("that closed, and it rose", vec![1, 2, 91], vec![91, 1], vec![(91, 1)]),
        ("all over it closed", vec![1, 91], vec![91], vec![]),
        ("a new one came in between", vec![1, 91], vec![1, 3, 91], vec![]),
        ("it closed itself", vec![1, 91], vec![1], vec![]),
        ("it was the topmost", vec![91, 1], vec![91, 1], vec![]),
        ("two of the app changed places", vec![1, 91, 92], vec![1, 92, 91], vec![(92, 91)]),
        ("they did, over theirs", vec![1, 91, 92], vec![92, 91, 1], vec![(91, 1), (92, 91)]),
        // So it is asked again after each: `tests/over.rs`.
        ("a dialog brought its owner up", vec![1, 91, 92], vec![91, 92, 1], vec![(91, 1)]),
        ("the dialog is back, and its owner isn't yet", vec![1, 91, 92], vec![92, 1, 91], vec![(92, 91)]),
    ] {
        let before: Vec<_> = before.into_iter().map(|w| (w, app(w))).collect();
        assert_eq!(risen(9, &before, &now), laid, "{what}");
    }
}
