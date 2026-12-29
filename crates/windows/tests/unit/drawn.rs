use super::*;

/// What can't be told counts as not drawn.
#[test]
fn a_page_without_a_window_is_not_drawn() {
    let desktop = desk::shell();
    assert_eq!(up(desktop), None, "the desktop is in no page of a browser");
    assert_eq!(up(0), None);
    let now = clock::now();
    assert!(!sight::told(0, now) && !sight::told(-1, now));
    if !display_off() {
        assert!(why(desktop, false) == UNKNOWN && why(desktop, true) == COVERED, "which of the two it is");
    }
}

/// A minimised window stays one, whatever else is so. With the display off that is said too, as the front wouldn't help then.
#[test]
fn a_minimised_window_with_the_display_off_is_both() {
    for named in [true, false] {
        assert_eq!(says(true, true, named), MINIMISED_AND_OFF);
        assert_eq!(says(true, false, named), MINIMISED);
        assert_eq!(says(false, true, named), OFF);
    }
    assert!(says(false, false, true) == NOT && says(false, false, false) == UNKNOWN);
}

/// As a link leads on, both windows of a tab could say that they hold its page.
#[test]
fn one_window_holds_a_page_or_none_is_taken() {
    let (yes, no) = (Some(true), Some(false));
    for (all, one) in [
        (&[][..], None),
        (&[(7, yes)][..], Some(7)),
        (&[(6, no), (7, yes)][..], Some(7)),
        (&[(7, yes), (8, yes)][..], None),
        // One that couldn't be asked may be the other that says so.
        (&[(7, yes), (8, None)][..], None),
        (&[(6, None)][..], None),
    ] {
        assert_eq!(only(all.iter().copied()), one, "{all:?}");
    }
}

/// An element that can't be asked: each question to it fails, as if it were gone.
#[test]
fn a_question_that_fails_is_no_answer() {
    let gone = Element(None);
    assert!(chromium(&gone), "whose page it is isn't known, so it isn't told unjudged");
    assert_eq!(of(&gone, 0, 0, desk::shell()), Some(0), "and in which window neither");
    assert!(pages::busy(&gone), "nor that it is all there");
}

/// A page that the walk through a list leaves to another window is found there. If no walk finds it, it is remembered, once.
#[test]
fn a_page_that_no_window_took_is_remembered() {
    let (main, page, other) = (5, [42, 1], [42, 2]);
    let mut d = Drawing::default();
    d.leaves(main, &page);
    d.finds(&page);
    assert!(d.left.is_empty(), "found in the second one");
    d.leaves(main, &page);
    d.leaves(main, &page);
    d.finds(&other);
    assert_eq!(d.left, [(main, page.to_vec())], "found in neither");
}
