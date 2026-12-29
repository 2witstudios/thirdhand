use super::*;

#[test]
fn a_frame_is_known_by_the_browsers_own_number() {
    // As Chrome gave them: a page, a frame in it, a part of the browser's own window, and a window.
    assert_eq!(of(&[42, 262284, 4, 6, 20, 17]), Some((6, 20)));
    assert_eq!(of(&[42, 262284, 4, 7, 21, 22]), Some((7, 21)));
    assert_eq!(of(&[42, 262284, 4, 0, 0, 712]), None);
    assert_eq!(of(&[42, 262284]), None);
    assert_eq!(of(&[]), None);
}

#[test]
fn another_page_begins_where_the_number_changes() {
    let (page, frame) = (Some((6, 20)), Some((7, 21)));
    // What a website can have said counts only where there is no number.
    assert!(other(page, frame, || false));
    assert!(!other(page, page, || true));
    assert!(other(None, frame, || true));
    assert!(other(page, None, || true));
    assert!(!other(page, None, || false));
}
