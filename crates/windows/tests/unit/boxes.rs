use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

use super::*;

/// A part of a dialog: its class, text, number and style.
type Part = (&'static str, &'static str, isize, u32);

const SHOWN: u32 = WS_VISIBLE.0;
/// As the system makes them (Server 2025 and Windows 11 on ARM, run 52299426947).
const TEXT: Part = ("Static", "Delete these files?", 65535, SHOWN | 0x2080);
const PICTURE: Part = ("Static", "", 20, SHOWN | 3);
const YES: Part = ("Button", "&Yes", 6, SHOWN | 1);
const NO: Part = ("Button", "&No", 7, SHOWN);

/// A dialog, far off the screen and never in front.
struct Made(HWND, Vec<HWND>);

fn window((class, text, number, style): Part, at: i32, within: Option<HWND>) -> HWND {
    let (class, text, style) = (HSTRING::from(class), HSTRING::from(text), WINDOW_STYLE(style));
    let number = Some(HMENU(number as *mut _)).filter(|_| within.is_some());
    // SAFETY: strings that outlive the call, and classes of the system's.
    unsafe {
        CreateWindowExW(WS_EX_NOACTIVATE, &class, &text, style, at, at, 200, 100, within, number, None, None)
    }
    .unwrap()
}

impl Made {
    fn of(parts: &[Part]) -> Made {
        let made = window(("#32770", "Check", 0, WS_POPUP.0 | SHOWN), -9000, None);
        let within = |(c, t, n, style): &Part| window((c, t, *n, style | WS_CHILD.0), 0, Some(made));
        Made(made, parts.iter().map(within).collect())
    }

    fn read(&self) -> Option<Vec<Node>> {
        read(self.0.0 as isize)
    }
}

impl Drop for Made {
    fn drop(&mut self) {
        // SAFETY: a window of this thread.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

#[test]
fn a_box_of_the_systems_is_read() {
    let with = ("Button", "Save && &Close", 1, SHOWN);
    let all = Made::of(&[YES, NO, with, PICTURE, TEXT]).read().unwrap();
    let words: Vec<_> = all.iter().map(|n| (n.control.words(), n.control.disabled)).collect();
    let is = ["Check", "Yes", "No", "Save & Close", "Delete these files?"];
    assert_eq!(words, is.map(|w| (w, false)));
}

/// Each is the box above but for one thing, which would be left out of what an agent and the guard are told.
#[test]
fn an_apps_own_dialog_is_not_taken_for_one() {
    let long: &str = "word ".repeat(201).leak();
    let own: [(&str, &[Part]); 13] = [
        ("a field", &[YES, TEXT, ("Edit", "", 3, SHOWN)]),
        ("a hidden part", &[YES, TEXT, ("Button", "&No", 7, 0)]),
        ("a text it draws itself", &[YES, TEXT, ("Static", "", 3, SHOWN | 13)]),
        ("the same, with other words for itself", &[YES, ("Static", "Fine", 65535, SHOWN | 13)]),
        ("a drawing for the picture", &[YES, TEXT, ("Static", "", 20, SHOWN | 14)]),
        ("a picture with words", &[YES, TEXT, ("Static", "Careful", 20, SHOWN | 3)]),
        ("two pictures", &[YES, TEXT, PICTURE, PICTURE]),
        ("two texts", &[YES, TEXT, TEXT]),
        ("a text that says nothing", &[YES, ("Static", "", 65535, SHOWN)]),
        ("a very long text", &[YES, ("Static", long, 65535, SHOWN)]),
        ("a button with another number", &[YES, TEXT, ("Button", "&More", 12, SHOWN)]),
        ("a button that shows a picture", &[YES, TEXT, ("Button", "&No", 7, SHOWN | 0x80)]),
        ("no button", &[TEXT, PICTURE]),
    ];
    let taken: Vec<_> = own.iter().filter(|(_, p)| Made::of(p).read().is_some()).map(|(n, _)| n).collect();
    assert!(taken.is_empty(), "{taken:?}");
}

#[test]
fn with_another_over_it_none_of_its_buttons_can_be_pressed() {
    let made = Made::of(&[YES, NO, TEXT]);
    // SAFETY: a window of this thread. The system does the same to the owner of a box.
    let _ = unsafe { EnableWindow(made.0, false) };
    assert!(made.read().unwrap().iter().all(|n| n.control.disabled));
}

#[test]
fn only_the_whole_box_as_it_was_seen_is_answered() {
    let made = Made::of(&[YES, NO, TEXT]);
    let seen: HashMap<Id, Node> = (0..).map(Id).zip(made.read().unwrap()).collect();
    let still = || again(seen.values().find(|n| n.control.label == "Yes").unwrap(), &seen).is_some();
    let says = |text: &str| {
        // SAFETY: as above.
        unsafe { SetWindowTextW(made.1[2], &HSTRING::from(text)) }.unwrap();
    };
    assert!(still());
    says("Delete all files?");
    assert!(!still());
    says("Delete these files?");
    assert!(still());
    // SAFETY: as above.
    unsafe { DestroyWindow(made.1[1]) }.unwrap();
    assert!(!still(), "a button is gone");
}
