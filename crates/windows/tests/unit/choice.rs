use windows::Win32::UI::Input::KeyboardAndMouse::{VK_1, VK_LWIN};

use super::{LAST, how, pressed};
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
