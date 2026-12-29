//! The icon beside the clock, and how another process of ours says that it was meant.

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, Ordering};

use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const CLASS: PCWSTR = w!("thirdhand icon");
/// What the icon tells its window, and what that then says to its thread's loop. Any program can post either: it opens a
/// window that no program can press.
const TOLD: u32 = WM_APP;
const MEANT: u32 = WM_APP + 1;
static OURS: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

/// Puts it there. It belongs to this thread, whose loop asks [`meant`] of each message.
pub fn show() {
    // SAFETY: the names outlive the process, and the window is this thread's for as long as that lives.
    unsafe {
        let of = GetModuleHandleW(None).unwrap_or_default().into();
        let class =
            WNDCLASSW { lpfnWndProc: Some(proc), hInstance: of, lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        // Never shown. One for messages alone wouldn't hear that the taskbar began anew.
        let (none, own) = (WINDOW_EX_STYLE(0), WS_POPUP);
        if let Ok(window) = CreateWindowExW(none, CLASS, None, own, 0, 0, 0, 0, None, None, Some(of), None) {
            put(window);
        }
    }
}

/// Whether the person pressed it, or `thirdhand settings` was run.
pub(crate) fn meant(m: &MSG) -> bool {
    m.message == MEANT
}

/// Says to the process that stays that the person wants its settings. False if it has no icon yet.
pub fn press() -> bool {
    // SAFETY: the name outlives the call, and the message holds numbers.
    unsafe {
        FindWindowW(CLASS, None).is_ok_and(|w| PostMessageW(Some(w), MEANT, WPARAM(0), LPARAM(0)).is_ok())
    }
}

/// Takes it away, or it would stay there until the mouse comes by.
pub(crate) fn hide() {
    let of = HWND(OURS.load(Ordering::SeqCst));
    let icon =
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: of, ..Default::default() };
    // SAFETY: passed with its size.
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &icon) };
}

fn put(window: HWND) {
    OURS.store(window.0, Ordering::SeqCst);
    let mut icon = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TOLD,
        // SAFETY: Windows' own icon.
        hIcon: unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default(),
        ..Default::default()
    };
    icon.szTip.iter_mut().zip("thirdhand".encode_utf16()).for_each(|(to, from)| *to = from);
    // SAFETY: passed with its size.
    let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &icon) };
}

unsafe extern "system" fn proc(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the name outlives the call, and the rest is passed on as it came.
    unsafe {
        if message == TOLD && [WM_LBUTTONUP, WM_RBUTTONUP].contains(&(l.0 as u32)) {
            let _ = PostMessageW(Some(h), MEANT, WPARAM(0), LPARAM(0));
        } else if message == MEANT || message == RegisterWindowMessageW(w!("TaskbarCreated")) {
            // Any program can take it away, so `thirdhand settings` brings it back.
            put(h);
        } else if ![WM_CLOSE, WM_SYSCOMMAND].contains(&message) {
            // Those two come from a program, since it offers people no such button.
            return DefWindowProcW(h, message, w, l);
        }
    }
    LRESULT(0)
}

#[cfg(test)]
#[path = "../tests/unit/icon.rs"]
mod tests;
