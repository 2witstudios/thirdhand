//! The person's clicks, while something is done in an app behind their window.
//!
//! A menu lies over that window for some milliseconds before it is put back on its app. A click just then
//! would choose what lies under the pointer. The system shows a click to who asked for it before it decides
//! which window gets it, and waits. So the menu goes first, and the click then lands in the person's window.
//! Only where a button goes down is looked at, nothing is kept, and it ends soon after the last step.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::channel;

use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::PtInRect;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GA_ROOT, GetAncestor, GetMessageW, GetWindowRect, HHOOK, KillTimer, MSG, MSLLHOOKSTRUCT,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_MOUSE_LL, WM_APP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_TIMER, WindowFromPoint,
};

use crate::desk::{self, at};
use crate::{ears, front, quirks};

const WATCH: u32 = WM_APP + 1;
/// A click that reached nobody: its release goes nowhere either.
static KEPT: AtomicBool = AtomicBool::new(false);

/// Looks after the person's clicks from now on, for as long as an app may still open something.
pub(crate) fn watch() {
    static THREAD: OnceLock<u32> = OnceLock::new();
    let thread = *THREAD.get_or_init(|| {
        let (ready, is_ready) = channel();
        std::thread::spawn(move || {
            // SAFETY: the message lives here. Asking for one gives this thread a queue others can post to.
            let id = unsafe {
                let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
                // The pointer waits for this thread, so it goes before others, on a busy computer too.
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
                GetCurrentThreadId()
            };
            let _ = ready.send(id);
            run();
        });
        is_ready.recv().unwrap_or(0)
    });
    // SAFETY: carries no pointers.
    let _ = unsafe { PostThreadMessageW(thread, WATCH, WPARAM(0), LPARAM(0)) };
}

fn run() {
    let (mut hook, mut timer, mut m): (Option<HHOOK>, usize, MSG) = (None, 0, MSG::default());
    // SAFETY: the message lives here, the hook and the timer are this thread's own, and the function lives as
    // long as the program.
    unsafe {
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WATCH {
                hook = hook.or_else(|| SetWindowsHookExW(WH_MOUSE_LL, Some(clicked), None, 0).ok());
                timer = SetTimer(None, timer, quirks::LATE.as_millis() as u32, None);
            } else if m.message == WM_TIMER {
                let _ = KillTimer(None, timer);
                timer = 0;
                if let Some(hook) = hook.take() {
                    let _ = UnhookWindowsHookEx(hook);
                }
            }
        }
    }
}

/// The mouse did something, and the system waits for this to end.
unsafe extern "system" fn clicked(code: i32, what: WPARAM, l: LPARAM) -> LRESULT {
    let what_now = what.0 as u32;
    if code >= 0 && [WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_MBUTTONDOWN].contains(&what_now) {
        // SAFETY: the system passes this structure with every such call.
        let spot = unsafe { (*(l.0 as *const MSLLHOOKSTRUCT)).pt };
        let through = clear(spot);
        KEPT.store(!through, SeqCst);
        if !through {
            return LRESULT(1);
        }
    } else if [WM_LBUTTONUP, WM_RBUTTONUP, WM_MBUTTONUP].contains(&what_now) && KEPT.swap(false, SeqCst) {
        return LRESULT(1);
    }
    // SAFETY: passed on as it came.
    unsafe { CallNextHookEx(None, code, what, l) }
}

/// Takes away what an app that is worked in has just opened over the person's window at this spot. False if
/// it is still there in the end: then the click goes nowhere, rather than choose something.
fn clear(spot: POINT) -> bool {
    let Some((window, _)) = in_the_way(spot) else { return true };
    ears::until(desk::app_of(window), quirks::CLICK, || match in_the_way(spot) {
        Some((window, theirs)) => {
            front::lay(window, theirs);
            false
        }
        None => true,
    })
}

/// The window at this spot, and the person's, if the first has just come over the second.
fn in_the_way(spot: POINT) -> Option<(isize, isize)> {
    // SAFETY: takes a place and a handle.
    let window = unsafe { GetAncestor(WindowFromPoint(spot), GA_ROOT) }.0 as isize;
    let theirs = desk::front()?;
    let mut place = RECT::default();
    // SAFETY: the rectangle lives here.
    let under = unsafe { GetWindowRect(at(theirs), &mut place).is_ok() && PtInRect(&place, spot).as_bool() };
    (under && front::came_over(window, theirs)).then_some((window, theirs))
}
