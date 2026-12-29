//! What the form does with its own window: comes forward, raises itself, stays where it is, or opens a dialog.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// What a test sends for this window to raise itself.
pub(crate) const RAISE: u32 = WM_APP + 1;
/// And for this it opens a dialog of its own, which doesn't become the active window. With a 1 it is the second.
pub(crate) const DIALOG: u32 = WM_APP + 2;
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

unsafe extern "system" fn plain(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: passed on as it came.
    unsafe { DefWindowProcW(h, message, w, l) }
}

/// One text, named by the word before it. Nothing here gives it the focus, as the system's own dialogs do.
pub(crate) fn dialog(owner: HWND, second: bool) {
    let (title, label) = if second { (w!("Tools"), w!("Motto")) } else { (w!("Dialog"), w!("Nickname")) };
    let class =
        WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: w!("ContractDialog"), ..Default::default() };
    let show = |class: PCWSTR, words, style, (x, y, width, height), of| {
        let none = WINDOW_EX_STYLE(0);
        // SAFETY: the owner or the parent is ours, and the words outlive the call.
        unsafe { CreateWindowExW(none, class, words, style, x, y, width, height, Some(of), None, None, None) }
    };
    // SAFETY: the class and its name live as long as the program.
    unsafe { RegisterClassW(&class) };
    if let Ok(new) = show(class.lpszClassName, title, WS_POPUPWINDOW | WS_CAPTION, (60, 60, 320, 120), owner)
    {
        let inside = WS_CHILD | WS_VISIBLE;
        let _ = show(w!("Static"), label, inside, (10, 10, 80, 24), new);
        let _ = show(w!("Edit"), w!(""), inside | WS_TABSTOP | WS_BORDER, (100, 10, 180, 24), new);
        // SAFETY: a window of ours.
        let _ = unsafe { ShowWindow(new, SW_SHOWNOACTIVATE) };
    }
}
