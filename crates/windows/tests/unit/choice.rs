use windows::Win32::UI::Input::KeyboardAndMouse::{VK_1, VK_LWIN};

use super::{LAST, Last, Lent, how, pressed};
use crate::lock;

#[test]
fn it_goes_by_what_they_did_last() {
    let button = Some(r"Appid: C:\Windows\System32\notepad.exe");
    for (what, list, escaped, now, part, chosen) in [
        ("a window from the list", true, false, true, None, true),
        ("a window from the list by touch, which we don't hear", true, false, false, None, true),
        ("Escape in the list", true, true, true, None, false),
        ("Escape or the Windows key in the start menu", false, true, true, None, false),
        ("the app's button", false, false, true, Some(button), true),
        ("the start button", false, false, true, Some(Some("StartButton")), false),
        ("the clock or the quick settings", false, false, true, Some(Some("SystemTrayIcon")), false),
        ("where the taskbar is empty", false, false, true, Some(Some("TaskbarFrame")), false),
        ("the taskbar doesn't say", false, false, true, Some(None), true),
        ("Return in the start menu", false, false, true, None, true),
        ("a button a while ago", false, false, false, Some(button), false),
        ("letters in the start menu a while ago", false, false, false, None, false),
    ] {
        assert!(how(list, escaped, now, part.map(|p| p.map(str::to_owned))) == chosen, "{what}");
    }
}

#[test]
fn the_windows_key_leaves_nothing_if_it_was_for_another_key() {
    for (keys, leaves) in [(vec![VK_LWIN], true), (vec![VK_LWIN, VK_1], false)] {
        keys.iter().for_each(|k| pressed(*k, false));
        keys.iter().rev().for_each(|k| pressed(*k, true));
        assert!(lock(&LAST).escaped == leaves, "{keys:?}");
    }
}

/// Their own app was in front after what they had open, and now the lent one is. Whoever looks first, the report of that or
/// we as we give the front back, it comes to the same.
#[test]
fn an_app_that_is_back_goes_by_what_they_did_just_now() {
    let last = Last { clicked: 0, taskbar: None, escaped: false, windows: false };
    let button = Last { taskbar: Some((5, 5)), ..last };
    let number = Last { escaped: true, windows: true, ..last };
    for (what, last, now, seen, chosen) in [
        ("its button, just now", button, true, Some(7), None),
        ("its button, a while ago", button, false, None, None),
        ("another app from the list", last, true, None, None),
        ("the Windows key with a number, just now", number, true, None, Some(true)),
        ("the Windows key a while ago", number, false, None, None),
    ] {
        let mut lent = Lent { pid: 1, seen: Some(7), over: true, ..Lent::default() };
        // Twice, as both look.
        for _ in 0..2 {
            lent.again(last, now);
            assert!((lent.seen, lent.chosen, lent.over) == (seen, chosen, false), "{what}");
        }
    }
}
