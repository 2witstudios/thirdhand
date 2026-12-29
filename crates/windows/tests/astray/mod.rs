//! A key of the agent's that lands in the person's window all the same, as that came in front while the key was on its way.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::scene::*;

pub(crate) const TOLD: &str = "Another window came in front just as a key was sent, and may have got it.";
/// The window that comes in front as the next Return is on its way.
static COMES: AtomicIsize = AtomicIsize::new(0);

/// Windows asks this while the key is being sent. Only the test looks at keys like this, on a machine nobody types on.
unsafe extern "system" fn on_its_way(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    let down = code >= 0 && what.0 as u32 == WM_KEYDOWN;
    // SAFETY: for these codes Windows passes such a record.
    if down && unsafe { &*(about.0 as *const KBDLLHOOKSTRUCT) }.vkCode == u32::from(VK_RETURN.0) {
        let window = COMES.swap(0, Ordering::SeqCst);
        if window != 0 {
            comes(HWND(window as _));
        }
    }
    // SAFETY: passes on what came.
    unsafe { CallNextHookEx(None, code, what, about) }
}

/// The key lands in theirs, which nobody can keep from happening, and the answer to that very call says so.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_that_went_astray_is_told_at_once() {
    let s = scene("astray");
    s.they_click("Contract", FIELD);
    pause(2200);
    s.mine();
    let (ready, is_ready) = mpsc::channel();
    // It goes with the test's process. SAFETY: ordinary calls, on the thread that then waits for messages.
    std::thread::spawn(move || unsafe {
        ready.send(SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_its_way), None, 0).is_ok()).unwrap();
        let _ = GetMessageW(&mut MSG::default(), None, 0, 0);
    });
    assert!(is_ready.recv().unwrap(), "the test can't tell when the key goes");
    COMES.store(window("Theirs").unwrap().0 as isize, Ordering::SeqCst);
    let out = s.key("return");
    pause(200);
    assert_eq!(
        (text("Theirs").as_str(), text("Contract").as_str()),
        ("done", "mine"),
        "it didn't go astray: {out}"
    );
    assert!(out.matches(TOLD).count() == 1 && !out.contains("1. confirmed"), "{out}");
    // Said once, and the next key to the agent's window is a key like any other.
    s.comes("Contract");
    s.mine();
    let out = s.key("return");
    assert!(!out.contains(TOLD), "{out}");
}
