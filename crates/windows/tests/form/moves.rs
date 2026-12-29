//! What the form does with its own window: comes forward, raises itself, or stays where it is.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What a test sends for this window to raise itself.
pub(crate) const RAISE: u32 = WM_APP + 1;
pub(crate) static SLOW: AtomicBool = AtomicBool::new(false);

/// Whether a click leaves this window where it is.
pub(crate) fn slow(window: HWND, on: bool) {
    SLOW.store(on, SeqCst);
    // SAFETY: a window of ours, and a number.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style | if on { WS_EX_NOACTIVATE.0 as isize } else { 0 });
    }
}

/// Over all others, without the keyboard.
pub(crate) fn raise(window: HWND) {
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: a window of ours, and numbers.
    let _ = unsafe { SetWindowPos(window, Some(HWND_TOP), 0, 0, 0, 0, how) };
}

/// As the app a person is using.
pub(crate) fn come_forward(window: HWND) {
    // SAFETY: takes handles and numbers, and the threads are parted again.
    unsafe {
        let (me, them) = (GetCurrentThreadId(), GetWindowThreadProcessId(GetForegroundWindow(), None));
        let joined = me != them && AttachThreadInput(me, them, true).as_bool();
        let _ = SetForegroundWindow(window);
        if joined {
            let _ = AttachThreadInput(me, them, false);
        }
    }
}
