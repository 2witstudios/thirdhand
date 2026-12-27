//! The person's desktop and the keys that stop everything.

use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The keys that stop everything, the first that no other app has.
const KEYS: [(HOT_KEY_MODIFIERS, VIRTUAL_KEY); 3] = [
    (HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0), VK_ESCAPE),
    (HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_SHIFT.0), VK_ESCAPE),
    (HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0), VK_PAUSE),
];

/// Calls `stop` each time the person presses the stop key, on this thread, for as long as the process
/// lives.
pub fn stop_key(stop: impl Fn()) {
    // SAFETY: the keys and the messages belong to this thread, and the message lives here.
    unsafe {
        for (held, key) in KEYS {
            if RegisterHotKey(None, 1, held | MOD_NOREPEAT, key.0.into()).is_ok() {
                break;
            }
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_HOTKEY {
                stop();
                let _ = MessageBeep(MB_ICONHAND);
            }
            DispatchMessageW(&m);
        }
    }
}

/// For the tests of a hosted machine, where nobody's hand is on the mouse: a made-up click counts as the
/// person's when it could go astray. The shipped program never calls this.
#[doc(hidden)]
pub fn made_up_clicks_are_theirs() {
    crate::clicks::MADE_UP_TOO.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// For the same tests: writes down there what becomes of each part of a click, and loses the release of a press that
/// was held back, if asked to.
#[doc(hidden)]
pub fn clicks_are_noted(book: &std::path::Path, loses: bool) {
    let file = std::fs::OpenOptions::new().append(true).create(true).open(book);
    *crate::lock(&crate::stuck::NOTES) = file.ok();
    crate::stuck::LOSES.store(loses, std::sync::atomic::Ordering::SeqCst);
}

/// Whether this process is on a desktop. Services are not, and see nothing.
pub fn has_a_desktop() -> bool {
    let mut session = 0;
    // SAFETY: writes to a number of ours.
    unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }.is_ok() && session != 0
}

/// Ends this process at once. The ordinary way first cuts off the other threads, and hangs for good if
/// one of them held a lock.
pub fn end() -> ! {
    crate::held::let_go();
    // SAFETY: ends this very process.
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    std::process::exit(0)
}
