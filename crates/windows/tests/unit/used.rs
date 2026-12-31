use windows::Win32::UI::Input::KeyboardAndMouse::{VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP, VK_RETURN};

use super::*;

/// None of them runs, and nothing is listened to: that is how it is for a browser before it is first looked at.
const BROWSER: u32 = u32::MAX - 1;
const OTHER: u32 = u32::MAX - 2;
const UNKNOWN: u32 = u32::MAX - 3;

/// One test, as all of it is one record. Its times are far ahead, where nothing real is noted.
#[test]
fn a_touch_counts_for_the_app_that_got_it_and_for_all_if_nobody_knows() {
    crate::ears::start();
    assert_ne!(BEFORE.load(SeqCst), u64::MAX, "the last touch before we listened is taken in");

    let at = u64::MAX / 2;
    touched(Some(OTHER), at);
    assert!(since(OTHER, at) && !may_be_since(BROWSER, at), "they were in the other app");
    touched(Some(BROWSER), at + 1);
    assert!(since(BROWSER, at + 1), "they were in the browser");
    assert!(!may_be_since(BROWSER, at + 2), "and that is over");

    begins(at + 10);
    assert!(may_be_since(UNKNOWN, at + 10) && !since(UNKNOWN, at + 10), "before we listened it can be any");
    assert!(!may_be_since(UNKNOWN, at + 11));

    touched(None, at + 20);
    assert!(since(UNKNOWN, at + 20) && !since(UNKNOWN, at + 21), "while the front changes it can be any");
    touched(Some(0), at + 30);
    assert!(since(UNKNOWN, at + 30) && !since(UNKNOWN, at + 31), "a window that is gone was any app's");
    in_another_window_of_the_browser_it_isnt_one_in_this(at + 1_000);
}

/// A file window belongs to one window of a browser, and only a page in that one can have asked for it.
fn in_another_window_of_the_browser_it_isnt_one_in_this(at: u64) {
    // Numbers that no window has.
    const APP: u32 = u32::MAX - 7;
    let (this, other) = (1, 2);
    touched(Some(APP), at);
    note((APP, other), at);
    assert!(may_be_since(APP, at) && !may_be_in(APP, Some(this), at), "they were in the other one");
    assert!(may_be_in(APP, Some(other), at) && !may_be_in(APP, Some(other), at + 1));
    assert!(may_be_in(APP, None, at), "a file window that belongs to none: any touch in the app counts");

    note((APP, 0), at + 1);
    assert!(may_be_in(APP, Some(this), at + 1), "a list or a question can be any window's");
    assert!(!may_be_in(APP - 1, Some(this), at + 1), "but not another app's");
    touched_in(0, at + 2);
    assert!(may_be_in(APP, Some(this), at + 2), "nobody knows where that was");

    note((APP, this), at + 3 + KEPT);
    assert_eq!(lock(&IN).keys().filter(|(app, _)| *app == APP).count(), 1, "what is long ago is forgotten");
}

#[test]
fn a_key_for_music_can_be_for_any_app() {
    for key in [VK_MEDIA_NEXT_TRACK, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP, VK_MEDIA_PLAY_PAUSE] {
        assert_eq!(whose(key.0, Some(OTHER)), None);
    }
    assert_eq!(whose(VK_RETURN.0, Some(OTHER)), Some(OTHER));
    assert_eq!(whose(VK_RETURN.0, None), None);
}
