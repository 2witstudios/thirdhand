//! The mark that keeps a window from coming forward by itself while something is done in its app.
//!
//! It stays on a window until somebody takes it off, and a click of the person's doesn't bring such a window
//! forward either. So each also has a note on it that says until when: if this process is ended meanwhile,
//! whoever finds the note takes the mark off.

use std::sync::{Condvar, Mutex, Once, PoisonError};

use engine::hands::Moment;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetPropW, GetWindowLongPtrW, RemovePropW, SetPropW, SetWindowLongPtrW, WS_EX_NOACTIVATE,
};
use windows::core::{PCWSTR, w};

use crate::desk::{self, Win, at};
use crate::{clock, ears, lock, quirks};

struct Held {
    window: isize,
    pid: u32,
    end: Moment,
}

static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());
static MORE: Condvar = Condvar::new();
const NOTE: PCWSTR = w!("thirdhand holds this until");
const MARK: isize = WS_EX_NOACTIVATE.0 as isize;

fn is_marked(window: isize) -> bool {
    // SAFETY: takes a handle and a number; a window that is gone gives 0.
    unsafe { GetWindowLongPtrW(at(window), GWL_EXSTYLE) & MARK != 0 }
}

/// Holds an app's windows for a moment, or for longer if they already are.
pub(crate) fn hold(pid: u32, windows: &[Win]) {
    let end = clock::now() + quirks::HUSH;
    let mut held = lock(&HELD);
    for w in windows.iter().filter(|w| !desk::draws_itself(&w.class)) {
        let old = held.iter_mut().find(|h| h.window == w.handle);
        // One that is so by its app's own wish stays so.
        if old.is_none() && is_marked(w.handle) {
            continue;
        }
        // The note first, by the system's clock: so no mark is ever without one.
        let over = ears::tick() + quirks::HUSH.as_millis() as u64;
        // SAFETY: a handle, a name that lives as long as the program, and a number.
        let noted = unsafe { SetPropW(at(w.handle), NOTE, Some(HANDLE(over as _))) }.is_ok();
        if let Some(old) = old {
            old.end = end;
        } else if noted && mark(w.handle, true) {
            held.push(Held { window: w.handle, pid, end });
        }
    }
    drop(held);
    static LIFTER: Once = Once::new();
    LIFTER.call_once(|| drop(std::thread::spawn(lifter)));
    MORE.notify_all();
}

pub(crate) fn is_held(window: isize) -> bool {
    lock(&HELD).iter().any(|h| h.window == window)
}

/// Marks a window, or takes mark and note away. True if it is so then.
fn mark(window: isize, on: bool) -> bool {
    // SAFETY: a handle, numbers, and a name that lives as long as the program.
    unsafe {
        if is_marked(window) != on {
            let was = GetWindowLongPtrW(at(window), GWL_EXSTYLE);
            // What this gives back is the style before, which can be 0. So look whether it took.
            SetWindowLongPtrW(at(window), GWL_EXSTYLE, was ^ MARK);
        }
        if !on {
            let _ = RemovePropW(at(window), NOTE);
        }
    }
    is_marked(window) == on
}

pub(crate) fn lift(pid: u32) {
    lock(&HELD).retain(|h| h.pid != pid || !mark(h.window, false));
}

/// Lifts it when the time is up, whatever became of whoever asked for it.
fn lifter() {
    let mut held = lock(&HELD);
    loop {
        let now = clock::now();
        held.retain(|h| {
            let over = h.end <= now;
            if over {
                mark(h.window, false);
            }
            !over
        });
        let next = held.iter().map(|h| h.end).min();
        held = match next {
            Some(end) => MORE.wait_timeout(held, clock::left(end)).unwrap_or_else(PoisonError::into_inner).0,
            None => MORE.wait(held).unwrap_or_else(PoisonError::into_inner),
        };
    }
}

/// Lifts what a thirdhand that was ended has left behind. One that still runs lifts its own in time, so only
/// what is overdue is touched.
#[allow(dead_code)]
pub(crate) fn let_go() {
    // SAFETY: takes a handle and a name that lives as long as the program.
    let until = |w: &Win| unsafe { GetPropW(at(w.handle), NOTE) }.0 as u64;
    let left = || desk::windows().into_iter().filter(|w| until(w) != 0);
    if left().next().is_some() {
        std::thread::park_timeout(quirks::HUSH * 2);
    }
    for w in left().filter(|w| until(w) + 200 < ears::tick()) {
        mark(w.handle, false);
    }
}
