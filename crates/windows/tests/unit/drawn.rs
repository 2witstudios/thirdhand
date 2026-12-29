use std::time::Duration;

use super::*;

/// What can't be told counts as not drawn.
#[test]
fn a_page_without_a_window_is_not_drawn() {
    let desktop = desk::shell();
    assert_eq!(up(desktop), None, "the desktop is in no page of a browser");
    assert_eq!(up(0), None);
    let now = clock::now();
    assert!(!told(0, now) && !told(-1, now) && !draws(0, now));
    if !display_off() {
        assert!(why(desktop, false) == UNKNOWN && why(desktop, true) == NOT, "which of the two it is");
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

/// One that was just shown isn't told yet as it is now, nor one that may just have been drawn anew. And nothing is known of one
/// that nobody listens to, so nothing carries over from an earlier look.
#[test]
fn a_page_counts_from_a_while_after_its_window_is_shown() {
    // Any window that is shown will do.
    let window = desk::shell();
    let (pid, shown) = (desk::process_of(window), Moment(Duration::from_secs(3600)));
    let put = || heard(|h| (h.anew, _) = (Moment::default(), h.shown.insert(window, shown)));
    listens(pid, true);
    put();
    assert!(!told(window, shown) && !told(window, shown + quirks::DRAWS / 2));
    assert!(told(window, shown + quirks::DRAWS));
    heard(|h| h.anew = shown + quirks::DRAWS);
    assert!(!told(window, shown + quirks::DRAWS) && told(window, shown + quirks::DRAWS * 2));
    listens(pid, false);
    put();
    assert!(!told(window, shown + quirks::DRAWS * 9), "nobody listens");
    let began = clock::now();
    assert!(draws(window, began) && clock::now().since(began) >= quirks::DRAWS, "it is watched instead");
    listens(pid, true);
    assert!(!told(window, clock::now()), "what was heard before is forgotten");
    listens(pid, false);
}
