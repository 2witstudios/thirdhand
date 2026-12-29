use super::*;

/// The desktop's own window is neither a box nor a radio button, so it says nothing about being on.
#[test]
fn what_says_nothing_about_being_on_is_not_told_as_off() {
    let desktop = window(crate::desk::shell(), true).unwrap();
    assert_eq!((desktop.tick(false), desktop.tick(true)), (None, None));
    // Asked the other way it seems to say something.
    assert!(!desktop.yes(UIA_SelectionItemIsSelectedPropertyId));
    // And so both a box and a radio button are told as neither on nor off.
    assert_eq!([false, true].map(|radio| crate::read::tick(&desktop, radio)), [Tick::Mixed; 2]);
}

/// What lies around a page in Chrome: its boxes, the window it is drawn in, and the browser's own window.
fn way_up(boxes: usize, view: View) -> isize {
    let mut row = vec![(true, 0); boxes + 1];
    row.extend([(false, 7), (true, 1)]);
    let up = |at: &usize| (at + 1..row.len()).find(|i| view == View::All || row[*i].0);
    nearest(0, up, |at| Some(row[*at].1))
}

#[test]
fn the_window_of_a_page_is_found_though_a_look_leaves_it_out() {
    assert_eq!(way_up(0, LIES_IN), 7);
    assert_eq!(way_up(30, LIES_IN), 7, "however deep it lies");
    assert_eq!(way_up(0, View::Told), 1, "a look's own view goes past it, to the browser's");
}

#[test]
fn one_that_names_no_window_or_cannot_be_asked_has_none() {
    assert_eq!(nearest(0, |at| (*at < 9).then_some(at + 1), |_| Some(0)), 0);
    assert_eq!(nearest(0, |at| Some(at + 1), |at| (*at < 3).then_some(0)), 0);
}
