//! The person's clicks in the moment something opens behind their window.
//!
//! A menu lies over that window for some milliseconds before it is put back on its app. A click just then
//! would choose what lies under the pointer. The system shows a click to who asked for it before it decides
//! which window gets it, and waits. So the menu goes first, and the click then lands in the person's window.
//!
//! The pointer waits for whoever asked, at each of its moves. So this is asked for just before a step opens
//! something, and no longer once that lies behind. Only where a button goes down is looked at, and nothing
//! is kept.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};

use hands::Moment;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::PtInRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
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
use crate::{clock, ears, lock, order, quirks};

/// Something is about to open.
const WATCH: u32 = WM_APP + 1;
/// It has.
const OPENED: u32 = WM_APP + 2;
/// Whoever waits to hear that the system agreed.
static ASKS: Mutex<Option<Sender<bool>>> = Mutex::new(None);
static WATCHING: AtomicBool = AtomicBool::new(false);
/// A click that reached nobody: its release goes nowhere either.
static KEPT: AtomicBool = AtomicBool::new(false);

/// Looks after the person's clicks while an app behind their window opens something. False if the system
/// doesn't let us.
pub(crate) fn watch(pid: u32) -> bool {
    if desk::front().is_some_and(|w| desk::app_of(w) == pid) {
        return true;
    }
    let (tell, said) = channel();
    *lock(&ASKS) = Some(tell);
    post(WATCH) && said.recv_timeout(quirks::CLICK).unwrap_or(false)
}

/// An app that is worked in from behind has shown a window.
pub(crate) fn opened() {
    if WATCHING.load(SeqCst) {
        post(OPENED);
    }
}

fn post(what: u32) -> bool {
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
    unsafe { PostThreadMessageW(thread, what, WPARAM(0), LPARAM(0)) }.is_ok()
}

fn run() {
    let (mut hook, mut timer, mut end): (Option<HHOOK>, usize, Moment) = (None, 0, clock::now());
    let mut m = MSG::default();
    // SAFETY: the message lives here, the hook and the timer are this thread's own, and the function lives as
    // long as the program.
    unsafe {
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            match m.message {
                WATCH => {
                    let us = GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0));
                    hook = hook.or_else(|| SetWindowsHookExW(WH_MOUSE_LL, Some(clicked), us, 0).ok());
                    WATCHING.store(hook.is_some(), SeqCst);
                    if let Some(tell) = lock(&ASKS).take() {
                        let _ = tell.send(hook.is_some());
                    }
                    end = clock::now() + quirks::OPENS;
                    timer = SetTimer(None, timer, quirks::OPENS.as_millis() as u32, None);
                }
                // Some raise it once more right after showing it.
                OPENED if hook.is_some() => {
                    let soon = clock::left(end).min(quirks::RAISES);
                    timer = SetTimer(None, timer, soon.as_millis() as u32, None);
                }
                WM_TIMER if !clock::left(end).is_zero() && order::anything_over() => {}
                WM_TIMER => {
                    let _ = KillTimer(None, timer);
                    timer = 0;
                    WATCHING.store(false, SeqCst);
                    if let Some(hook) = hook.take() {
                        let _ = UnhookWindowsHookEx(hook);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The mouse did something, and the system waits for this to end.
unsafe extern "system" fn clicked(code: i32, what: WPARAM, l: LPARAM) -> LRESULT {
    let now = what.0 as u32;
    if code >= 0 && [WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_MBUTTONDOWN].contains(&now) {
        // SAFETY: the system passes this structure with every such call.
        let spot = unsafe { (*(l.0 as *const MSLLHOOKSTRUCT)).pt };
        let through = clear(spot);
        KEPT.store(!through, SeqCst);
        if !through {
            return LRESULT(1);
        }
    } else if [WM_LBUTTONUP, WM_RBUTTONUP, WM_MBUTTONUP].contains(&now) && KEPT.swap(false, SeqCst) {
        return LRESULT(1);
    }
    // SAFETY: passed on as it came.
    unsafe { CallNextHookEx(None, code, what, l) }
}

/// Takes away what an app that is worked in has just opened over the person's window at this spot. False if
/// it is still there in the end: then the click goes nowhere, rather than choose something.
fn clear(spot: POINT) -> bool {
    let Some((window, _)) = in_the_way(spot) else { return true };
    let mut asked = Vec::new();
    ears::until(desk::app_of(window), quirks::CLICK, || {
        let Some((window, theirs)) = in_the_way(spot) else { return true };
        if !asked.contains(&window) {
            asked.push(window);
            std::thread::spawn(move || order::lay_now(window, theirs));
        }
        false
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
    (under && order::came_over(window, theirs)).then_some((window, theirs))
}
