//! The icon beside the clock, and how another process of ours says that it was meant.

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::channel;

use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::desk;

const CLASS: PCWSTR = w!("thirdhand icon");
/// What the icon tells its window, and what that then says to its thread's loop. Any program can post either: it opens a
/// window that no program can press.
const TOLD: u32 = WM_APP;
const MEANT: u32 = WM_APP + 1;
static OURS: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

/// Puts it there, and calls `settings` each time the person presses it or `thirdhand settings` is run. On a thread of its
/// own, since Explorer can take its time, and the stop key can't wait for that. Once this returns, its window is there.
pub fn show(settings: impl Fn() + Send + 'static) {
    let (tell, told) = channel();
    std::thread::spawn(move || {
        let made = window();
        let _ = tell.send(());
        let Ok(window) = made else { return };
        put(window);
        let mut m = MSG::default();
        // SAFETY: the window is this thread's, and the message lives here.
        unsafe {
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                if m.message == MEANT {
                    settings();
                }
                DispatchMessageW(&m);
            }
        }
    });
    let _ = told.recv();
}

/// The window that hears of it. Never shown. One for messages alone wouldn't hear that the taskbar began anew.
fn window() -> windows::core::Result<HWND> {
    // SAFETY: the names outlive the process.
    unsafe {
        let of = GetModuleHandleW(None).unwrap_or_default().into();
        let class =
            WNDCLASSW { lpfnWndProc: Some(proc), hInstance: of, lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        let (none, own) = (WINDOW_EX_STYLE(0), WS_POPUP);
        CreateWindowExW(none, CLASS, None, own, 0, 0, 0, 0, None, None, Some(of), None)
    }
}

/// Says to this process that the person wants its settings. False if it has no icon yet.
pub fn press(process: u32) -> bool {
    let mut last = None;
    // SAFETY: the name outlives the calls, and the message holds numbers.
    unsafe {
        while let Ok(window) = FindWindowExW(None, last, CLASS, None) {
            if desk::app_of(window.0 as isize) == process {
                return PostMessageW(Some(window), MEANT, WPARAM(0), LPARAM(0)).is_ok();
            }
            last = Some(window);
        }
    }
    false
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
