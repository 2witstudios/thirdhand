//! Keeps the pages of covered Chrome windows readable.
//!
//! Chrome stops drawing a window that is completely covered, and then its page isn't told to anyone.
//! Behind a maximised window that is the normal case. It does draw covered windows while Windows shows
//! its own previews, and knows those by the name of their window's class. An invisible one of ours, one
//! pixel off the screen, keeps the pages there and moves nothing.

use std::sync::mpsc::channel;
use std::sync::{Mutex, OnceLock};

use engine::hands::Moment;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, RegisterClassW, SW_HIDE,
    SW_SHOWNOACTIVATE, SetTimer, ShowWindow, ShowWindowAsync, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

use crate::desk::at;
use crate::{clock, lock, quirks};

#[derive(Default)]
struct Use {
    /// The browsers that saw it come.
    told: Vec<u32>,
    last: Moment,
}

static USE: Mutex<Option<Use>> = Mutex::new(None);

/// Shows it for this browser. True if the browser hadn't seen it yet, so its page may still be coming.
pub(crate) fn show(pid: u32) -> bool {
    let mut held = lock(&USE);
    let used = held.get_or_insert_default();
    used.last = clock::now();
    if used.told.contains(&pid) {
        return false;
    }
    used.told.push(pid);
    drop(held);
    anew();
    true
}

/// Hides and shows it: a browser started since hasn't seen it come.
pub(crate) fn anew() {
    // Only for the trial: as if every browser missed it.
    if std::env::var_os("TRIAL_MISSED").is_some() {
        return;
    }
    static WINDOW: OnceLock<isize> = OnceLock::new();
    let window = *WINDOW.get_or_init(make);
    // SAFETY: a window of ours, shown and hidden by its own thread.
    unsafe {
        let _ = ShowWindowAsync(at(window), SW_HIDE);
        let _ = ShowWindowAsync(at(window), SW_SHOWNOACTIVATE);
    }
}

/// Only for the trial: it goes away after 2 s instead of 45, for more rounds in less time.
fn soon() -> bool {
    std::env::var_os("TRIAL_SOON").is_some()
}

fn make() -> isize {
    let (tell, made) = channel();
    // SAFETY: the class and its name live as long as the program, and the window belongs to this thread.
    std::thread::spawn(move || unsafe {
        // Chrome goes by this name.
        let name = w!("TaskListThumbnailWnd");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: name, ..Default::default() });
        let (ex, far) = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, -32_000);
        let window = CreateWindowExW(ex, name, None, WS_POPUP, far, far, 1, 1, None, None, None, None);
        let window = window.unwrap_or_default();
        let _ = tell.send(window.0 as isize);
        SetTimer(Some(window), 1, if soon() { 250 } else { 5000 }, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
    });
    made.recv().unwrap_or(0)
}

/// Goes away after a while without use: until then every covered Chrome window on this computer draws.
unsafe extern "system" fn proc(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_TIMER {
        let mut held = lock(&USE);
        let idle = held.as_mut().filter(|u| !u.told.is_empty());
        if let Some(used) = idle.filter(|u| {
            clock::now().since(u.last)
                > if soon() { std::time::Duration::from_secs(2) } else { quirks::PREVIEW }
        }) {
            used.told.clear();
            drop(held);
            // SAFETY: a window of ours, on its own thread.
            let _ = unsafe { ShowWindow(h, SW_HIDE) };
        }
        return LRESULT(0);
    }
    // SAFETY: passed on as it came.
    unsafe { DefWindowProcW(h, message, w, l) }
}
