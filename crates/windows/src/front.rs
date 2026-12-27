//! The front: lent to an app for a moment, given back, and kept from apps that take it by themselves.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, Once, PoisonError};

use hands::Moment;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GWL_EXSTYLE, GetWindowLongPtrW, IsIconic, LSFW_LOCK, LSFW_UNLOCK,
    LockSetForegroundWindow, SW_RESTORE, SetForegroundWindow, SetWindowLongPtrW, ShowWindow,
    WS_EX_NOACTIVATE,
};

use crate::desk::{self, Joined, Win, at};
use crate::{clock, ears, lock, quirks};

/// The front, while an app has it from us.
struct Lent {
    /// The window that had it.
    theirs: isize,
    pid: u32,
    since: u64,
}

#[derive(Default)]
struct State {
    lent: Option<Lent>,
    /// The window last in front that nobody of ours put there.
    last: isize,
    /// Apps something was done in, and until when they are kept back.
    touched: HashMap<u32, (u64, Moment)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// Rings at each change of the front.
static CAME: Condvar = Condvar::new();

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(lock(&STATE).get_or_insert_default())
}

fn is_front(window: isize) -> bool {
    desk::front() == Some(window)
}

/// Brings a window forward. Windows lets only the thread in front hand the front on, so this one joins
/// that one for the moment.
fn to_front(window: isize) -> bool {
    if is_front(window) {
        return true;
    }
    guard(false);
    // SAFETY: calls that take handles and numbers. The threads are parted again before this ends.
    unsafe {
        if IsIconic(at(window)).as_bool() {
            let _ = ShowWindow(at(window), SW_RESTORE);
        }
        let _ = SetForegroundWindow(at(window));
        if !is_front(window) {
            let me = GetCurrentThreadId();
            let them = desk::front().map_or(0, desk::thread_of);
            let _joined = desk::Joined::new(me, them);
            let _ = BringWindowToTop(at(window));
            let _ = SetForegroundWindow(at(window));
        }
    }
    let end = clock::now() + quirks::FRONT;
    let mut state = lock(&STATE);
    while !is_front(window) {
        let left = clock::left(end).min(quirks::UNANNOUNCED);
        if left.is_zero() {
            return false;
        }
        state = CAME.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
    }
    true
}

/// Has Windows let no app take the front, or let them again. A click or Alt of the person's lifts it.
fn guard(on: bool) {
    static ON: AtomicBool = AtomicBool::new(false);
    if ON.swap(on, SeqCst) == on && !on {
        return;
    }
    let code = if on { LSFW_LOCK } else { LSFW_UNLOCK };
    // SAFETY: takes a number.
    let alone = unsafe { LockSetForegroundWindow(code) };
    if alone.is_err() {
        // Only the thread in front may.
        // SAFETY: takes nothing.
        let me = unsafe { GetCurrentThreadId() };
        let _joined = Joined::new(me, desk::front().map_or(0, desk::thread_of));
        // SAFETY: takes a number.
        let joined = unsafe { LockSetForegroundWindow(code) };
        clock::trace(&format!("guard {on}: {alone:?}, joined {joined:?}"));
    } else {
        clock::trace(&format!("guard {on}: alone"));
    }
}

/// Lends an app the front.
pub(crate) fn bring(pid: u32, window: isize) -> bool {
    let theirs = desk::front();
    if theirs.is_some_and(|w| desk::owner(w) == pid) {
        return true;
    }
    lift(|p| p == pid);
    let since = ears::tick();
    state(|s| s.lent = theirs.map(|theirs| Lent { theirs, pid, since }));
    to_front(window)
}

/// Gives it back, unless the person has chosen another window since.
pub(crate) fn give_back() {
    let Some(lent) = state(|s| s.lent.take()) else { return };
    let still = desk::front().is_none_or(|w| desk::owner(w) == lent.pid);
    if still && !ears::switched_since(lent.since) {
        to_front(lent.theirs);
    }
}

/// Sees that a window that was just put back on the screen stays behind. Its app may bring it forward a
/// moment later.
pub(crate) fn keep_back(pid: u32, window: isize, theirs: Option<isize>) {
    let Some(theirs) = theirs.filter(|w| desk::owner(*w) != pid) else { return };
    if ears::until(pid, quirks::RESTORED, || is_front(window)) {
        to_front(theirs);
    }
}

/// A window came forward. If it is one we did something in, and neither we nor the person brought it, the
/// front goes back to where it was.
pub(crate) fn came(window: isize) {
    let pid = desk::owner(window);
    let back = state(|s| {
        let lent = s.lent.as_ref().is_some_and(|l| l.pid == pid);
        let kept = s.touched.get(&pid).filter(|t| t.1 > clock::now());
        let by_itself = !lent && kept.is_some_and(|t| !ears::switched_since(t.0));
        if by_itself {
            return (s.last != 0).then_some(s.last);
        }
        if !lent {
            s.last = window;
        }
        None
    });
    CAME.notify_all();
    if let Some(back) = back.filter(|b| desk::owner(*b) != pid) {
        to_front(back);
    }
}

/// An app was opened for an agent, and Windows gives a new one the front. It goes back to the window that
/// had it, now or when the app's own comes up.
pub(crate) fn opened(pid: u32, theirs: Option<isize>, since: u64) {
    let Some(theirs) = theirs.filter(|w| desk::owner(*w) != pid) else { return };
    state(|s| {
        s.touched.insert(pid, (since, clock::now() + quirks::LATE));
        s.last = theirs;
    });
    if desk::front().is_some_and(|w| desk::owner(w) == pid) && !ears::switched_since(since) {
        to_front(theirs);
    }
}

/// Keeps an app's windows from coming forward by themselves while something is done in them.
pub(crate) fn hush(pid: u32, windows: &[Win]) {
    let end = clock::now() + quirks::HUSH;
    state(|s| {
        if s.last == 0 {
            s.last = desk::front().unwrap_or(0);
        }
        s.touched.insert(pid, (ears::tick(), clock::now() + quirks::LATE));
    });
    guard(true);
    let mut held = lock(&HELD);
    // The guard ends with the last of these, so it has one of its own.
    held.retain(|h| h.window != 0);
    held.push(Held { window: 0, pid: 0, end });
    for w in windows.iter().filter(|w| !desk::draws_itself(&w.class)) {
        if let Some(old) = held.iter_mut().find(|h| h.window == w.handle) {
            old.end = end;
        } else if set(w.handle, true) {
            held.push(Held { window: w.handle, pid, end });
        }
    }
    drop(held);
    static LIFTER: Once = Once::new();
    LIFTER.call_once(|| drop(std::thread::spawn(lifter)));
    MORE.notify_all();
}

struct Held {
    window: isize,
    pid: u32,
    end: Moment,
}

static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());
static MORE: Condvar = Condvar::new();

/// Sets or takes away the mark that a window doesn't come forward. False if it already was so.
fn set(window: isize, on: bool) -> bool {
    let mark = WS_EX_NOACTIVATE.0 as isize;
    // SAFETY: takes a handle and numbers; a window that is gone gives 0.
    unsafe {
        let was = GetWindowLongPtrW(at(window), GWL_EXSTYLE);
        if (was & mark != 0) == on {
            return false;
        }
        // What this gives back is the style before, which can be 0. So look whether it took.
        SetWindowLongPtrW(at(window), GWL_EXSTYLE, was ^ mark);
        (GetWindowLongPtrW(at(window), GWL_EXSTYLE) & mark != 0) == on
    }
}

fn lift(which: impl Fn(u32) -> bool) {
    lock(&HELD).retain(|h| {
        let lifted = which(h.pid);
        if lifted {
            set(h.window, false);
        }
        !lifted
    });
}

/// Lifts it when the time is up, whatever became of whoever asked for it.
fn lifter() {
    let mut held = lock(&HELD);
    loop {
        let now = clock::now();
        held.retain(|h| {
            let over = h.end <= now;
            if over {
                set(h.window, false);
            }
            !over
        });
        let next = held.iter().map(|h| h.end).min();
        if next.is_none() {
            guard(false);
        }
        held = match next {
            Some(end) => MORE.wait_timeout(held, clock::left(end)).unwrap_or_else(PoisonError::into_inner).0,
            None => MORE.wait(held).unwrap_or_else(PoisonError::into_inner),
        };
    }
}
