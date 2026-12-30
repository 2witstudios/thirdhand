//! What lies over what: an app that is worked in from behind stays behind, with all that it opens.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::Duration;

use engine::hands::{Moment, Ticket};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GW_HWNDPREV, GetAncestor, GetWindow, GetWindowRect, HWND_TOP, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSENDCHANGING, SWP_NOSIZE, SetWindowPos,
};

use crate::desk::{self, Win, always_on_top, at};
use crate::front::{self, State, state, theirs};
use crate::{clicks, clock, ears, lock, quirks};

/// Puts the windows of an app that was opened for an agent behind the one in front then. Windows lays a new
/// window on top even when it doesn't get the front, and a click meant for the person's own would land in it.
pub(crate) fn lay_behind(pid: u32, windows: &[Win]) {
    let Some((theirs, since)) = state(|s| s.opened.get(&pid).copied()) else { return };
    if windows.is_empty() {
        return;
    }
    let over = !state(|s| s.kept(pid));
    if over || ears::switched_since(since) {
        state(|s| s.opened.remove(&pid));
        return;
    }
    // Not behind the desktop, and not among the windows that are always on top.
    if always_on_top(theirs)
        || desk::app_of(theirs) == pid
        || !desk::windows().iter().any(|w| w.handle == theirs)
    {
        return;
    }
    for w in windows {
        lay(w.handle, theirs);
    }
}

/// A window that an app has made or shown. Lists, menus and dialogs open on top of everything, also those of
/// an app behind others, and there the person's next click could land in them. So one that comes from
/// something done here lies on its own app, and no higher.
pub(crate) fn lay_on_its_app(window: isize) {
    // SAFETY: takes a handle.
    if unsafe { GetAncestor(at(window), GA_ROOT) } != at(window) {
        return;
    }
    let (pid, front) = (desk::app_of(window), theirs());
    if !state(|s| s.kept(pid)) || front.is_some_and(|w| desk::app_of(w) == pid) {
        return;
    }
    if desk::shown(window) {
        clicks::opened();
    }
    let all = desk::windows();
    // Below the one in front: a menu's shadow is a window too, and may lie on top already.
    let behind = all.iter().position(|w| Some(w.handle) == front).map_or(0, |at| at + 1);
    let Some(under) = all[behind..].iter().find(|w| w.handle != window && desk::app_of(w.handle) == pid)
    else {
        return;
    };
    // SAFETY: handles and numbers. It waits for no app.
    unsafe {
        let above = GetWindow(at(under.handle), GW_HWNDPREV).unwrap_or(HWND_TOP);
        if above != at(window) {
            lay(window, above.0 as isize);
        }
    }
}

/// An app has changed the order of its windows. It may raise a dialog again some time after showing it, the
/// later the busier the computer is, and its first window comes up with it. What it raised over the window
/// in front goes back: a list onto its app, and the app itself right behind the one in front. A click of the
/// person's in their own window changes nothing about that. Going to the app does: see [`raise`].
pub(crate) fn reordered() {
    // An app that comes forward unreported is still said to be on top now; see `look`.
    if front::unnoted().is_some() {
        front::afresh();
    }
    let Some(front) = theirs().filter(|f| !always_on_top(*f) && !desk::is_desktop(*f)) else { return };
    let theirs = desk::app_of(front);
    let kept: Vec<(u32, Vec<isize>)> = state(|s| {
        let mine = |(pid, t): &(&u32, &(Ticket, Moment))| **pid != theirs && t.1 > clock::now();
        let kept = s.touched.iter().filter(mine);
        kept.map(|(pid, _)| (*pid, s.above.get(pid).cloned().unwrap_or_default())).collect()
    });
    if kept.is_empty() {
        return;
    }
    let all = desk::windows();
    let Some(at) = all.iter().position(|w| w.handle == front) else { return };
    let (over, below) = all.split_at(at);
    for (pid, before) in kept {
        let own = |w: &Win| desk::app_of(w.handle) == pid;
        let first = below.iter().position(own).map_or(0, |n| n - 1);
        // From the lowest up, so that they keep their order.
        for w in over.iter().rev().filter(|w| own(w) && !before.contains(&w.handle)) {
            lay(w.handle, below[first].handle);
        }
    }
}

/// Does something that brings up windows of an app from behind, and lays them back. What we do ourselves isn't announced to
/// us, so [`reordered`] hears nothing of it.
pub(crate) fn kept(pid: u32, does: impl FnOnce()) {
    // What is laid behind one that is always on top becomes one itself.
    let ordinary = || desk::windows().into_iter().filter(|w| !always_on_top(w.handle));
    let (before, since): (Vec<_>, _) = (ordinary().map(|w| (w.handle, w.pid)).collect(), ears::tick());
    does();
    let now = || ordinary().map(|w| w.handle).collect::<Vec<_>>();
    // At once, or the next focus takes the order before this for theirs. The owner of a dialog is found only once that is back.
    for _ in &before {
        // It can take as long as the app asks something. What the person laid otherwise by then stays so.
        if ears::switched_since(since) || desk::front().is_some_and(|w| desk::app_of(w) == pid) {
            return;
        }
        let Some(&(window, above)) = risen(pid, &before, &now()).first() else { return };
        lay_now(window, above);
    }
}

/// The app's windows that rose, and what each belongs under: the nearest that was over it and is still there. It rose if it
/// lies over that one now. The person may have brought up a window of theirs meanwhile, or closed one, and that alone moves
/// nothing. The owner of a dialog rises with it, and is named once that is back. The topmost are first.
fn risen(pid: u32, before: &[(isize, u32)], now: &[isize]) -> Vec<(isize, isize)> {
    let at = |window: isize| now.iter().position(|w| *w == window);
    let rose = |(n, &(window, _)): (usize, &(isize, u32))| {
        let (is, under) = (at(window)?, before[..n].iter().rev().find(|w| at(w.0).is_some())?.0);
        (is < at(under)?).then_some((window, under))
    };
    before.iter().enumerate().filter(|(_, w)| w.1 == pid).filter_map(rose).collect()
}

/// The window that is lent the front, and the one of its app that lay right over it: that can be the person's own.
static UNDER: Mutex<Option<(isize, isize)>> = Mutex::new(None);

/// This window of the app is brought in front of all.
pub(crate) fn lent(pid: u32, window: isize) {
    let over = desk::windows_of(pid, false).iter().map(|w| w.handle).take_while(|w| *w != window).last();
    *lock(&UNDER) = over.map(|over| (window, over));
}

/// The front goes back, and the window under the one that lay over it.
pub(crate) fn given_back() {
    if let Some((window, over)) = lock(&UNDER).take() {
        lay(window, over);
    }
}

/// Whether a window is one that an app has opened over the person's while something is done in it.
pub(crate) fn came_over(window: isize, theirs: isize) -> bool {
    let pid = desk::app_of(window);
    let new = |s: &mut State| s.kept(pid) && !s.above.get(&pid).is_some_and(|a| a.contains(&window));
    pid != 0 && pid != desk::app_of(theirs) && state(new)
}

/// Whether any such window lies there now.
pub(crate) fn anything_over() -> bool {
    let Some(theirs) = theirs() else { return false };
    let over = desk::windows().into_iter().take_while(|w| w.handle != theirs);
    over.into_iter().any(|w| came_over(w.handle, theirs))
}

/// Windows that were laid behind others: when, and where they are.
static LAID: Mutex<Vec<(u64, RECT)>> = Mutex::new(Vec::new());

/// Where they were laid so short ago that Windows may still send a click to them.
pub(crate) fn just_laid() -> Vec<RECT> {
    let mut laid = lock(&LAID);
    laid.retain(|(at, _)| ears::tick() - at < quirks::STRAYS.as_millis() as u64);
    laid.iter().map(|(_, place)| *place).collect()
}

/// How long ago something was laid behind another for the last time.
pub(crate) fn quiet() -> Duration {
    let last = lock(&LAID).iter().map(|(at, _)| *at).max();
    last.map_or(Duration::MAX, |at| Duration::from_millis(ears::tick() - at))
}

/// How often something was laid behind so far.
pub(crate) fn laid() -> u64 {
    TIMES.load(SeqCst)
}

static TIMES: AtomicU64 = AtomicU64::new(0);

fn note(window: isize) {
    TIMES.fetch_add(1, SeqCst);
    let mut place = RECT::default();
    // SAFETY: takes a handle, and the rectangle lives here.
    if unsafe { GetWindowRect(at(window), &mut place) }.is_ok() {
        lock(&LAID).push((ears::tick(), place));
    }
}

/// Lays a window right behind another. It waits for no app.
pub(crate) fn lay(window: isize, behind: isize) {
    note(window);
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
    // SAFETY: handles and numbers.
    let _ = unsafe { SetWindowPos(at(window), Some(at(behind)), 0, 0, 0, 0, how) };
}

/// The same, at once, also while its app is too busy to be asked. Whoever calls this waits for the app in the
/// end, so it is for a thread that has time.
pub(crate) fn lay_now(window: isize, behind: isize) {
    note(window);
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING;
    // SAFETY: handles and numbers.
    let _ = unsafe { SetWindowPos(at(window), Some(at(behind)), 0, 0, 0, 0, how) };
}

/// The person went to an app that was being kept behind. It may have been put back just as it came up.
pub(crate) fn raise(window: isize) {
    if desk::is_desktop(window) {
        return;
    }
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    // SAFETY: handles and numbers.
    let _ = unsafe { SetWindowPos(at(window), Some(HWND_TOP), 0, 0, 0, 0, how) };
}

#[cfg(test)]
#[path = "../tests/unit/order.rs"]
mod tests;
