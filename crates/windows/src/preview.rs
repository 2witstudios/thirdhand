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
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, IsWindowVisible, MSG, RegisterClassW,
    SW_HIDE, SW_SHOWNOACTIVATE, SetTimer, ShowWindow, ShowWindowAsync, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE,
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
static WINDOW: OnceLock<isize> = OnceLock::new();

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

/// Hides and shows it: a browser started since hasn't seen it come. A page that this hides for a moment has its own window hidden, which
/// is heard, so no other page has to wait for it.
pub(crate) fn anew() {
    let window = *WINDOW.get_or_init(make);
    // SAFETY: a window of ours, shown and hidden by its own thread.
    unsafe {
        let _ = ShowWindowAsync(at(window), SW_HIDE);
        let _ = ShowWindowAsync(at(window), SW_SHOWNOACTIVATE);
    }
}

/// Before this process ends. A browser goes on drawing its covered pages until it hears that the previews are gone, and it asks this window
/// for its class then. Windows doesn't say when every browser has, so it is given a moment.
pub(crate) fn ends() {
    // SAFETY: a window of ours, asked and then hidden by its own thread.
    let shown = WINDOW.get().is_some_and(|w| unsafe {
        IsWindowVisible(at(*w)).as_bool() && ShowWindowAsync(at(*w), SW_HIDE).as_bool()
    });
    if shown {
        let (_keep, never) = channel::<()>();
        let _ = never.recv_timeout(
            std::env::var("TRIAL_ENDS")
                .ok()
                .and_then(|ms| ms.parse().ok())
                .map_or(quirks::PREVIEW_ENDS, std::time::Duration::from_millis),
        );
    }
}

/// One of ours that was ended by force left the browsers drawing. They stop once they have heard one come and go.
pub(crate) fn begins() {
    anew();
    if let Some(window) = WINDOW.get() {
        // SAFETY: as above.
        let _ = unsafe { ShowWindowAsync(at(*window), SW_HIDE) };
    }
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
        SetTimer(Some(window), 1, 5000, None);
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
        if let Some(used) = idle.filter(|u| clock::now().since(u.last) > quirks::PREVIEW) {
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
