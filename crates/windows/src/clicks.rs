//! The person's clicks in the moment something opens behind their window.
//!
//! A menu lies over that window for some milliseconds before it is put back on its app. Windows also goes on
//! sending clicks to the menu for some 10 ms after that: it finds out what the pointer is over only when the
//! pointer moves, or when it makes up such a move itself. A click just then would choose from the menu.
//!
//! So Windows is asked to show us each click first. One that comes in that time is taken, and sent again
//! right after a move that goes nowhere: then it lands in the window the person sees. That one counts as
//! made up, so it can't answer a question of ours. Only where a button goes down or up is looked at, nothing
//! is kept, and it is asked for only from just before something opens until that lies behind.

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
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::desk::{self, at};
use crate::taken::{Heard, Taken, What};
use crate::{clock, ears, front, lock, order, quirks};

/// Something is about to open.
const WATCH: u32 = WM_APP + 1;
/// It has.
const OPENED: u32 = WM_APP + 2;
/// Whoever waits to hear that the system agreed.
static ASKS: Mutex<Option<Sender<bool>>> = Mutex::new(None);
/// For the tests: nobody's hand is on a hosted machine, so there made-up clicks count as the person's.
pub(crate) static MADE_UP_TOO: AtomicBool = AtomicBool::new(false);
static WATCHING: AtomicBool = AtomicBool::new(false);
/// What of the person's mouse was taken and hasn't been sent again yet.
static TAKEN: Mutex<Taken<Part>> = Mutex::new(Taken::new());

/// All there is to know about something the mouse did.
#[derive(Clone, Copy)]
struct Part {
    how: MOUSE_EVENT_FLAGS,
    data: u32,
    spot: POINT,
    /// The system's milliseconds. Two clicks become a double click by these.
    time: u32,
    /// Shift, Control and Alt, as they were held then.
    held: [bool; 3],
}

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
                OPENED if hook.is_some() => {
                    let soon = clock::left(end).min(quirks::STRAYS);
                    timer = SetTimer(None, timer, soon.as_millis() as u32, None);
                }
                WM_TIMER
                    if !clock::left(end).is_zero()
                        && (order::anything_over() || !order::just_laid().is_empty()) => {}
                // A release has to come through here like its press. Over a window with administrator's rights
                // we never hear of it, so there is an end to this.
                WM_TIMER if lock(&TAKEN).busy() && !clock::left(end + quirks::RELEASE).is_zero() => {}
                WM_TIMER => {
                    let _ = KillTimer(None, timer);
                    timer = 0;
                    WATCHING.store(false, SeqCst);
                    lock(&TAKEN).forget();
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
    // SAFETY: the system passes this structure with every such call.
    let mouse = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
    // A made-up click of any program goes on as it came, ours too.
    let real =
        mouse.flags & LLMHF_INJECTED == 0 || mouse.dwExtraInfo != ears::OURS && MADE_UP_TOO.load(SeqCst);
    if code >= 0
        && real
        && let Some((what, how, data)) = read(what.0 as u32, mouse.mouseData)
    {
        let part = Part { how, data, spot: mouse.pt, time: mouse.time, held: held() };
        let strays =
            matches!(what, What::Down(_)) && (strays_to(part.spot) || in_the_way(part.spot).is_some());
        match lock(&TAKEN).hear(what, part, strays) {
            Heard::Passes => {}
            Heard::Taken => return LRESULT(1),
            Heard::First => {
                std::thread::spawn(send_again);
                return LRESULT(1);
            }
        }
    }
    // SAFETY: passed on as it came.
    unsafe { CallNextHookEx(None, code, what, l) }
}

/// What it was, and how it is sent again.
fn read(message: u32, data: u32) -> Option<(What, MOUSE_EVENT_FLAGS, u32)> {
    // The upper half says how far the wheel went, which can be less than nothing, or which button it was.
    let (far, which) = (i32::from((data >> 16) as i16) as u32, data >> 16);
    Some(match message {
        WM_LBUTTONDOWN => (What::Down(0), MOUSEEVENTF_LEFTDOWN, 0),
        WM_LBUTTONUP => (What::Up(0), MOUSEEVENTF_LEFTUP, 0),
        WM_RBUTTONDOWN => (What::Down(3), MOUSEEVENTF_RIGHTDOWN, 0),
        WM_RBUTTONUP => (What::Up(3), MOUSEEVENTF_RIGHTUP, 0),
        WM_MBUTTONDOWN => (What::Down(4), MOUSEEVENTF_MIDDLEDOWN, 0),
        WM_MBUTTONUP => (What::Up(4), MOUSEEVENTF_MIDDLEUP, 0),
        WM_XBUTTONDOWN => (What::Down(which), MOUSEEVENTF_XDOWN, which),
        WM_XBUTTONUP => (What::Up(which), MOUSEEVENTF_XUP, which),
        WM_MOUSEWHEEL => (What::Wheel, MOUSEEVENTF_WHEEL, far),
        WM_MOUSEHWHEEL => (What::Wheel, MOUSEEVENTF_HWHEEL, far),
        _ => return None,
    })
}

fn held() -> [bool; 3] {
    // SAFETY: takes a key's number.
    [VK_SHIFT, VK_CONTROL, VK_MENU].map(|k| unsafe { GetAsyncKeyState(k.0.into()) } < 0)
}

/// Sends what was taken, in its order. A click is dropped if it still would land in the app that is worked
/// in, or if a key that changes its meaning isn't held any more, or if the system refuses it.
fn send_again() {
    loop {
        let next = lock(&TAKEN).next();
        let Some((what, part)) = next else { return };
        let fine =
            !matches!(what, What::Down(_)) || clear(part.spot) && theirs_at(part.spot) && held() == part.held;
        if !fine || !send(&part) {
            lock(&TAKEN).drop_it(what);
        }
    }
}

/// Sends it where it happened, right after a move, and puts the pointer back if it has gone on since. The
/// system lets nothing come between these.
fn send(part: &Part) -> bool {
    let input = |flags, dx, dy, data| {
        let (time, extra) = (part.time, ears::OURS);
        let mi = MOUSEINPUT { dx, dy, mouseData: data, dwFlags: flags, time, dwExtraInfo: extra };
        INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } }
    };
    let to = |spot: POINT| {
        let how = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        // SAFETY: takes numbers.
        let [x, y, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN]
            .map(|n| unsafe { GetSystemMetrics(n) });
        // The whole desktop is 65,536 wide and high here. The middle of the pixel is meant.
        let place = |at: i32, all: i32| (((2 * i64::from(at) + 1) << 15) / i64::from(all.max(1))) as i32;
        input(how, place(spot.x - x, w), place(spot.y - y, h), 0)
    };
    let mut now = part.spot;
    // SAFETY: the place lives here.
    let _ = unsafe { GetCursorPos(&mut now) };
    let click = input(sent_as(part.how), 0, 0, part.data);
    let all = if now == part.spot {
        vec![input(MOUSEEVENTF_MOVE, 0, 0, 0), click]
    } else {
        vec![to(part.spot), input(MOUSEEVENTF_MOVE, 0, 0, 0), click, to(now)]
    };
    // SAFETY: the inputs are passed with their size.
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) == all.len() as u32 }
}

/// Whether what lies here isn't of an app that is worked in.
fn theirs_at(spot: POINT) -> bool {
    // SAFETY: takes a place and a handle.
    let window = unsafe { GetAncestor(WindowFromPoint(spot), GA_ROOT) }.0 as isize;
    !front::state(|s| s.kept(desk::app_of(window)))
}

/// Whoever has their buttons the other way round has them turned once more on the way.
fn sent_as(button: MOUSE_EVENT_FLAGS) -> MOUSE_EVENT_FLAGS {
    // SAFETY: takes a number.
    if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } == 0 {
        return button;
    }
    match button {
        MOUSEEVENTF_LEFTDOWN => MOUSEEVENTF_RIGHTDOWN,
        MOUSEEVENTF_LEFTUP => MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_RIGHTDOWN => MOUSEEVENTF_LEFTDOWN,
        MOUSEEVENTF_RIGHTUP => MOUSEEVENTF_LEFTUP,
        other => other,
    }
}

/// Whether Windows may still send a click here to what lay here just now.
fn strays_to(spot: POINT) -> bool {
    // SAFETY: takes a rectangle of ours and a place.
    let within = |place: &RECT| unsafe { PtInRect(place, spot) }.as_bool();
    front::theirs().is_some_and(|w| covers(w, spot)) && order::just_laid().iter().any(within)
}

/// Takes away what an app that is worked in has just opened over the person's window at this spot. False if
/// it is still there in the end.
fn clear(spot: POINT) -> bool {
    let Some((window, _)) = in_the_way(spot) else { return true };
    ears::until(desk::app_of(window), quirks::CLICK, || {
        let Some((window, theirs)) = in_the_way(spot) else { return true };
        order::lay_now(window, theirs);
        false
    })
}

/// The window at this spot, and the person's, if the first has just come over the second.
fn in_the_way(spot: POINT) -> Option<(isize, isize)> {
    // SAFETY: takes a place and a handle.
    let window = unsafe { GetAncestor(WindowFromPoint(spot), GA_ROOT) }.0 as isize;
    let theirs = front::theirs()?;
    (covers(theirs, spot) && order::came_over(window, theirs)).then_some((window, theirs))
}

fn covers(window: isize, spot: POINT) -> bool {
    let mut place = RECT::default();
    // SAFETY: the rectangle lives here.
    unsafe { GetWindowRect(at(window), &mut place).is_ok() && PtInRect(&place, spot).as_bool() }
}
