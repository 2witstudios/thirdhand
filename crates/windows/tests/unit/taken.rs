use super::What::{Down, Up, Wheel};
use super::*;

/// All that is sent until nothing waits any more, but for the presses numbered here.
fn sent(taken: &mut Taken<u32>, but: &[u32]) -> Vec<(What, u32)> {
    let mut all = Vec::new();
    loop {
        let next = taken.next();
        if next.is_empty() {
            return all;
        }
        all.extend(taken.only(next, |n| !but.contains(n)));
    }
}

#[test]
fn what_cannot_stray_passes() {
    let mut t = Taken::new();
    for what in [Down(1), Up(1), Wheel] {
        assert_eq!(t.hear(what, 0, false), Heard::Passes);
    }
    assert_eq!(t.hear(Wheel, 0, true), Heard::Passes, "the wheel alone chooses nothing");
    assert!(!t.busy());
}

#[test]
fn all_that_comes_meanwhile_waits_in_its_order() {
    let mut t = Taken::new();
    assert_eq!(t.hear(Down(1), 1, true), Heard::First);
    let rest = [(Up(1), 2), (Down(2), 3), (Wheel, 4), (Up(2), 5)];
    for (what, n) in rest {
        assert_eq!(t.hear(what, n, false), Heard::Taken);
    }
    let all = [(Down(1), 1), (Up(1), 2), (Down(2), 3), (Wheel, 4), (Up(2), 5)];
    assert_eq!(t.next(), all, "together, so that nothing comes between a press and its release");
    assert_eq!(t.hear(Down(1), 6, false), Heard::Taken, "still being sent: this would overtake them");
    assert_eq!(sent(&mut t, &[]), [(Down(1), 6)]);
    assert!(!t.busy());
}

#[test]
fn a_release_after_its_press_was_sent() {
    let mut t = Taken::new();
    t.hear(Down(1), 1, true);
    assert_eq!(t.next(), [(Down(1), 1)]);
    t.hear(Up(1), 2, false);
    t.hear(Down(1), 3, false);
    assert_eq!(t.next(), [(Up(1), 2)], "by itself: the press after it may be given up");
    assert_eq!(sent(&mut t, &[]), [(Down(1), 3)]);
    // A drag: the button comes up much later.
    assert_eq!(t.hear(Up(1), 4, false), Heard::Passes);
    // Right after its press, something may have come over it once more.
    assert_eq!(t.hear(Up(1), 5, true), Heard::First);
    assert_eq!(sent(&mut t, &[]), [(Up(1), 5)]);
}

#[test]
fn a_release_nobody_heard_of_is_not_awaited_for_ever() {
    let mut t = Taken::new();
    t.hear(Down(1), 1, true);
    assert_eq!(sent(&mut t, &[1]), []);
    t.forget();
    assert!(!t.busy());
    assert_eq!([t.hear(Down(1), 2, false), t.hear(Up(1), 3, false)], [Heard::Passes; 2]);
}

#[test]
fn a_dropped_press_takes_its_release_along_and_no_other() {
    for late in [false, true] {
        let mut t = Taken::new();
        t.hear(Down(1), 1, true);
        if !late {
            t.hear(Down(2), 2, false);
            t.hear(Up(1), 3, false);
            t.hear(Up(2), 4, false);
            assert_eq!(sent(&mut t, &[1]), [(Down(2), 2), (Up(2), 4)]);
        } else {
            assert_eq!(sent(&mut t, &[1]), []);
            assert!(t.busy(), "its release is still to come");
            assert_eq!(t.hear(Down(2), 2, false), Heard::Passes);
            assert_eq!(t.hear(Up(1), 3, false), Heard::Taken);
        }
        assert!(!t.busy());
        assert_eq!(t.hear(Up(1), 5, false), Heard::Passes, "only once");
    }
}
