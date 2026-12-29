use super::*;

const PAGE: Option<Frame> = Some((6, 20));

#[test]
fn the_browsers_number_says_which_frame_it_is_in() {
    // As Chrome gave them: a page, a frame in it, and a part of the browser's own window.
    assert_eq!(own(&[42, 262284, 4, 6, 20, 17]), Own::In((6, 20)));
    assert_eq!(own(&[42, 262284, 4, 7, 21, 22]), Own::In((7, 21)));
    assert_eq!(own(&[42, 262284, 4, 0, 0, 712]), Own::Bare);
    assert_eq!(own(&[42, 262284]), Own::Odd);
    assert_eq!(own(&[42, 262284, 4, 6, 20, 1, 17]), Own::Odd);
    assert_eq!(own(&[]), Own::Odd);
}

#[test]
fn another_page_begins_where_the_number_changes_whatever_the_website_says() {
    let other = Own::In((7, 21));
    assert_eq!(begins(PAGE, other, false, || true), Begins::Page);
    assert_eq!(begins(PAGE, other, true, || true), Begins::Page);
    // Its address counts only by the browser's word, and without it the page is never the one around it.
    assert_eq!(begins(PAGE, other, false, || false), Begins::Untold);
    assert_eq!(begins(PAGE, other, true, || false), Begins::Untold);
    assert_eq!(begins(PAGE, Own::In((6, 20)), false, || true), Begins::Nothing);
}

#[test]
fn a_number_that_says_nothing_is_not_taken_for_the_same_page() {
    assert_eq!(begins(PAGE, Own::Odd, false, || true), Begins::Untold);
    assert_eq!(begins(PAGE, Own::Bare, false, || true), Begins::Nothing);
    // Where Chromium didn't make the page, its kind alone tells, as ever.
    assert_eq!(begins(None, Own::Odd, false, || true), Begins::Nothing);
    assert_eq!(begins(None, Own::Odd, true, || false), Begins::Page);
}
