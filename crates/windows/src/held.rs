//! The front held still while a step is done with nobody at the computer.
//!
//! Windows lets any app come forward when nobody has touched anything for some minutes, and one that was just
//! started until the next key or click. There the zero move helps nobody: it would keep the screen from
//! locking, or takes the right only from one app. So Windows is asked to let no app come forward for a moment.
//! It is for one computer, not for one app, and goes as soon as the person touches anything.

use std::sync::Mutex;

use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FOREGROUND_WINDOW_LOCK_CODE, LSFW_LOCK, LSFW_UNLOCK, LockSetForegroundWindow,
};

use crate::{choice, clicks, desk, ears, front, lock, quirks};

/// Takes back the right to come forward from an app that has just been in front or was clicked in. It keeps
/// that until the person next uses the keyboard, and Chrome comes forward by itself when its page is given
/// the focus: if another window has taken the front meanwhile, what the person types next would go into the
/// page. Only then, as this would also take the right from an app the person has just started.
pub(crate) fn no_more(pid: u32) {
    let may = front::state(|s| {
        // Any app may have been in front before we began to listen.
        let until = s.until.get(&pid).copied().unwrap_or_else(ears::began);
        s.now != pid && (choice::clicked_last(pid) || !ears::touched_since(until))
    });
    let Some(front) = desk::front() else { return };
    // With nobody there no key can go astray, and it would keep the screen from locking.
    if !may || ears::since_touched() > quirks::THERE {
        return;
    }
    // Windows grants the right to one program at a time, and the app in front and the desktop have it
    // anyway: so nothing is left with us that would have to be given back.
    // SAFETY: takes a number.
    let theirs = || unsafe { AllowSetForegroundWindow(desk::holder(front)) }.is_ok();
    // It may be granted only by who has it, or who gave the last input: a move of the mouse by nothing. Not
    // noted as done: not every change of the front is reported, and the app may have been there again.
    let _ = theirs() || clicks::moved_by_nothing() && theirs();
}

/// Until when, in the system's milliseconds.
static HELD: Mutex<Option<u64>> = Mutex::new(None);

fn ask(for_what: FOREGROUND_WINDOW_LOCK_CODE) -> bool {
    // SAFETY: takes a number.
    unsafe { LockSetForegroundWindow(for_what) }.is_ok()
}

/// Something is about to be done in an app. Whatever the person calls comes forward as ever: nothing is held if
/// they have done anything since the app was started, and in the last while.
pub(crate) fn hold(pid: u32) {
    let (now, there) = (ears::tick(), ears::since_touched() <= quirks::THERE);
    if there && ears::touched_since(desk::started(pid)) {
        return;
    }
    // Only who has the front or gave the last input may ask for it.
    if !(ask(LSFW_LOCK) || there && clicks::moved_by_nothing() && ask(LSFW_LOCK)) {
        return;
    }
    let first = lock(&HELD).replace(now + quirks::HUSH.as_millis() as u64).is_none();
    if ears::touched_since(now) {
        return let_go();
    }
    if first {
        drop(std::thread::spawn(until_it_is_over));
    }
}

fn until_it_is_over() {
    loop {
        let mut held = lock(&HELD);
        let left = held.map_or(0, |end| end.saturating_sub(ears::tick()));
        if left == 0 {
            if held.take().is_some() {
                ask(LSFW_UNLOCK);
            }
            return;
        }
        drop(held);
        std::thread::park_timeout(std::time::Duration::from_millis(left));
    }
}

pub(crate) fn holds() -> bool {
    lock(&HELD).is_some()
}

/// Lets apps come forward again at once.
pub(crate) fn let_go() {
    if lock(&HELD).take().is_some() {
        ask(LSFW_UNLOCK);
    }
}
