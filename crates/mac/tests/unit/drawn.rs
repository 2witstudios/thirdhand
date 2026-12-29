//! Whether a piece of a window can be seen between the others.

use engine::place::Place;

use super::*;

fn r(x: f64, y: f64, w: f64, h: f64) -> CGRect {
    CGRect::new(CGPoint::new(x, y), CGSize::new(w, h))
}

const DISPLAY: CGRect = CGRect { origin: CGPoint::ZERO, size: CGSize { width: 1000.0, height: 800.0 } };

#[test]
fn a_window_shows_if_nothing_lies_over_all_of_it() {
    let window = r(100.0, 100.0, 500.0, 400.0);
    assert!(shows(window, DISPLAY, &[]));
    assert!(shows(window, DISPLAY, &[r(100.0, 100.0, 460.0, 400.0)]));
    assert!(!shows(window, DISPLAY, &[r(0.0, 0.0, 1000.0, 800.0)]));
    assert!(!shows(window, DISPLAY, &[window]));
}

#[test]
fn several_windows_can_cover_it_together() {
    let window = r(100.0, 100.0, 500.0, 400.0);
    let (left, right) = (r(0.0, 0.0, 350.0, 800.0), r(350.0, 0.0, 400.0, 800.0));
    assert!(shows(window, DISPLAY, &[left]) && shows(window, DISPLAY, &[right]));
    assert!(!shows(window, DISPLAY, &[left, right]));
}

#[test]
fn a_sliver_is_nothing_that_shows() {
    let window = r(100.0, 100.0, 500.0, 400.0);
    assert!(!shows(window, DISPLAY, &[r(100.0, 104.0, 500.0, 396.0)]));
}

#[test]
fn what_is_off_the_display_shows_nothing() {
    let window = r(900.0, 100.0, 500.0, 400.0);
    assert!(shows(window, DISPLAY, &[]));
    assert!(!shows(window, DISPLAY, &[r(890.0, 90.0, 110.0, 450.0)]));
    assert!(!shows(r(1000.0, 0.0, 500.0, 400.0), DISPLAY, &[]));
}

#[test]
fn only_what_was_tried_goes_on() {
    let (chrome, safari, other_with_webkit) =
        (tried(true, false, false), tried(false, true, true), tried(false, true, false));
    assert!(chrome && safari && !other_with_webkit);
    // Firefox answers neither mark, and one that answers both isn't known.
    assert!(!tried(false, false, false) && !tried(true, true, false) && !tried(true, true, true));
}

/// Unlocked again, the screen saver gone, the display on: each was a break, so the time begins anew after it.
#[test]
fn a_lock_a_screen_saver_and_the_display_off_are_breaks() {
    let whole = |locked, displays: &[CGRect], saver: bool| {
        let over = saver.then_some((1, DISPLAY));
        let all = over.into_iter().chain([(7, r(10.0, 10.0, 500.0, 400.0))]).collect();
        Screen { displays: displays.to_vec(), locked, all: Some(all) }
    };
    assert_eq!(whole(false, &[DISPLAY], false).why(7), None);
    let locked = whole(true, &[DISPLAY], false);
    let (saver, off) = (whole(false, &[DISPLAY], true), whole(false, &[], false));
    assert_eq!([locked.why(7), saver.why(7), off.why(7)], [Some(NOT), Some(COVERED), Some(OFF)]);
}

/// The window for files shows a preview of the file that is selected, before or after the website's page as the browser has it.
#[test]
fn a_page_in_a_sheet_is_not_taken_for_the_one_of_the_window() {
    let of = |id, depth, role, page: &str| {
        let place = if page.is_empty() { Place::default() } else { Place::page(page, None) };
        Control { id: Id(id), role, depth, place, ..Control::default() }
    };
    let (window, sheet) = (of(1, 0, Role::Window, ""), of(2, 1, Role::Dialog, ""));
    let preview = of(3, 2, Role::Text, "file:///made/up.txt");
    let site = of(4, 1, Role::Button, "https://shop.example.com/");
    // What a page calls a dialog is in the page.
    let (asks, says) = (of(5, 1, Role::Dialog, "https://shop.example.com/"), of(6, 2, Role::Tab, ""));
    let found = |all: &[&Control]| {
        let all: Vec<Control> = all.iter().copied().cloned().collect();
        (page(&all).map(|c| c.id.0), in_no_sheet(&all).map(|c| c.id.0).collect::<Vec<_>>())
    };
    assert_eq!(found(&[&window, &sheet, &preview, &site]), (Some(4), vec![1, 4]));
    assert_eq!(found(&[&window, &site, &sheet, &preview]), (Some(4), vec![1, 4]));
    assert_eq!(found(&[&window, &asks, &says]), (Some(5), vec![1, 5, 6]));
    // A browser's own dialog can have the only page there is.
    assert_eq!(found(&[&window, &sheet, &preview]), (Some(3), vec![1]));
    assert_eq!(found(&[&window, &sheet, &says]), (None, vec![1]));
}
