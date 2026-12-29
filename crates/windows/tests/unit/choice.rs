use std::time::Duration;

use engine::hands::Moment;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_1, VK_LWIN};

use super::{LAST, Last, Lent, can_come, clicked, how, pressed};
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

/// Their own app was in front after what they had open, and now the lent one is. Whoever looks first, the report of that or
/// we as we give the front back, it comes to the same.
#[test]
fn an_app_that_is_back_goes_by_what_they_did_just_now() {
    let last = Last { clicked: 0, window: 0, taskbar: None, escaped: false, windows: false };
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

#[test]
fn a_click_is_waited_for_until_it_is_heard_or_too_late() {
    for (what, by, heard, ago, waits) in [
        ("it was heard", 5_000, 5_001, 0, false),
        ("in the same step as the last move", 5_000, 5_000, 34, true),
        ("and no longer", 5_000, 5_000, 35, false),
        ("later than that, and a step of the clock more than 70 ms", 5_016, 5_000, 85, true),
        ("and no longer than that", 5_016, 5_000, 86, false),
    ] {
        assert_eq!(can_come(by, heard, by + ago), waits, "{what}");
    }
}
