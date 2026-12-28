use super::Left::*;
use super::how;

#[test]
fn it_goes_by_what_they_did_last() {
    let button = Some(r"Appid: C:\Windows\System32\notepad.exe");
    for (what, clicked, list, escaped, part, left) in [
        ("a click in the app", true, false, false, None, With),
        ("a window from the list", false, true, false, None, With),
        ("Escape in the list", false, true, true, None, Without),
        ("Escape or the Windows key in the start menu", false, false, true, None, Without),
        ("the app's button", false, false, false, button, With),
        ("the start button", false, false, false, Some("StartButton"), Without),
        ("the clock or the quick settings", false, false, false, Some("SystemTrayIcon"), Without),
        ("where the taskbar is empty", false, false, false, Some("TaskbarFrame"), Without),
        ("the taskbar doesn't say", false, false, false, None, Unclear),
        ("Return in the start menu", false, false, false, None, Unclear),
    ] {
        assert!(how(clicked, list, escaped, part) == left, "{what}");
    }
}
