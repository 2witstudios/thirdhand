use std::time::Duration;

use engine::hands::Moment;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_1, VK_LWIN};

use super::{LAST, Lent, clicked, how, pressed};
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
fn what_they_did_last_is_what_counts() {
    for (keys, leaves) in [(vec![VK_LWIN], true), (vec![VK_LWIN, VK_1], false)] {
        keys.iter().for_each(|k| pressed(*k, false));
        keys.iter().rev().for_each(|k| pressed(*k, true));
        assert!(lock(&LAST).escaped == leaves, "{keys:?}");
    }
    // They were on the taskbar, but the last they did was a click in their own app. So nothing says that they chose the other.
    let mut lent = Lent::to(1);
    lent.opened(7, lent.since);
    lent.came(2);
    clicked(0, (0, 0));
    assert!(!lent.came(1) && lent.chosen(1).is_none(), "a click in their own app");
}

#[test]
fn what_they_opened_counts_only_from_the_lending_on() {
    let lent = Lent::to(1);
    for (what, when, counts) in [
        ("a click on the taskbar just before", Moment(lent.since.0 - Duration::from_millis(1)), false),
        ("one as it begins", lent.since, true),
        ("one after", Moment(lent.since.0 + Duration::from_millis(1)), true),
    ] {
        let mut now = lent;
        now.opened(7, when);
        assert!(now.seen.is_some() == counts, "{what}");
    }
}
