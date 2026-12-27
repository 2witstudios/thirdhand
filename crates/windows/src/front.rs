//! The front: lent to an app for a moment, given back, and kept from apps that take it by themselves.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, Once, PoisonError};

use hands::{Front, FrontRecord, Moment, Ticket, Who};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, GA_ROOT, GW_HWNDPREV, GWL_EXSTYLE, GetAncestor, GetWindow,
    GetWindowLongPtrW, HWND_TOP, IsIconic, SW_RESTORE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync,
    WS_EX_NOACTIVATE, WS_EX_TOPMOST,
};

use crate::desk::{self, Win, at};
use crate::{clicks, clock, ears, lock, quirks};

#[derive(Default)]
struct State {
    /// Who is in front, by the system's reports. The rules are the engine's.
    record: FrontRecord,
    /// The window last in front that nobody of ours put there.
    last: isize,
    /// Apps something was done in, and until when they are kept back.
    touched: HashMap<u32, (u64, Moment)>,
    /// Their windows that lay over the one in front before that, which is nobody's fault.
    above: HashMap<u32, Vec<isize>>,
    /// Apps opened for an agent, what was in front then, and since when.
    opened: HashMap<u32, (isize, u64)>,
}

impl State {
    /// Whether an app is one that is kept back.
    fn kept(&self, pid: u32) -> bool {
        self.touched.get(&pid).is_some_and(|t| t.1 > clock::now())
    }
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

/// Asks the system to bring a window forward. Waits for nobody: an app in front that hangs would hold
/// whoever joins it, so that is left to another thread.
fn ask_for(window: isize) {
    // SAFETY: calls that take handles and numbers.
    unsafe {
        if IsIconic(at(window)).as_bool() {
            let _ = ShowWindowAsync(at(window), SW_RESTORE);
        }
        let _ = SetForegroundWindow(at(window));
    }
    let Some(front) = desk::front().filter(|f| *f != window) else { return };
    if desk::answers(front, clock::now() + quirks::HANGS) {
        join_for(window, front);
    } else {
        drop(std::thread::spawn(move || join_for(window, front)));
    }
}

/// Windows lets only the thread in front hand the front on, so this one joins that one for the moment. It
/// also gives us leave to do it again without that, until the person's next key or click.
fn join_for(window: isize, front: isize) {
    // SAFETY: calls that take handles and numbers. The threads are parted again before this ends.
    unsafe {
        let _joined = desk::Joined::new(GetCurrentThreadId(), desk::thread_of(front));
        let _ = AllowSetForegroundWindow(GetCurrentProcessId());
        let _ = BringWindowToTop(at(window));
        let _ = SetForegroundWindow(at(window));
    }
}

/// Brings a window forward, and sees that it came.
fn to_front(window: isize) -> bool {
    if is_front(window) {
        return true;
    }
    ask_for(window);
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

/// The window to bring forward for an app: the one that had the front, or else its first.
fn window_of(run: u64) -> Option<isize> {
    let pid = u32::try_from(run).ok()?;
    let last = state(|s| s.last);
    if last != 0 && desk::app_of(last) == pid {
        return Some(last);
    }
    desk::windows_of(pid, false).first().map(|w| w.handle)
}

/// Who is in front. The system's word now goes before its reports, which come late or not at all. That asks
/// no app.
pub(crate) fn known() -> Front {
    afresh();
    state(|s| s.record.front())
}

/// Reads the system, in case a report is missing.
fn afresh() {
    if let Some(window) = desk::front() {
        came(window, clock::now());
    }
}

/// Reports may be missing: at the start, and when the desktop changes, as for a locked screen.
pub(crate) fn missed() {
    state(|s| s.record.missed(clock::now()));
    afresh();
}

/// Lends an app the front.
pub(crate) fn bring(pid: u32, window: isize, ticket: Ticket) -> bool {
    afresh();
    state(|s| s.record.borrowing(pid.into(), ticket));
    if desk::front().is_some_and(|w| desk::app_of(w) == pid) {
        return true;
    }
    lift(|p| p == pid);
    to_front(window)
}

/// Asks for the front to go back. Waits for nobody.
pub(crate) fn give_back() {
    afresh();
    let back = state(|s| s.record.giving_back(clock::now()));
    if let Some(window) = back.and_then(window_of) {
        ask_for(window);
    }
}

/// Sees that a window that was just put back on the screen stays behind. Its app may bring it forward a
/// moment later.
pub(crate) fn keep_back(pid: u32, window: isize, theirs: Option<isize>) {
    let Some(theirs) = theirs.filter(|w| desk::app_of(*w) != pid) else { return };
    if ears::until(pid, quirks::RESTORED, || is_front(window)) {
        to_front(theirs);
    }
}

/// The system says that this window is in front. An app that something was done in, and that neither we nor
/// the person brought forward, is sent back to where it was.
pub(crate) fn came(window: isize, when: Moment) {
    let pid = desk::app_of(window);
    if pid == 0 {
        return;
    }
    let idle = ears::idle();
    let (ours, back) = state(|s| {
        let ours = s.record.came(pid.into(), when, idle);
        let front = s.record.front();
        if matches!(front.by, Who::Us(_)) && front.theirs != Some(pid.into()) || ours.is_some() {
            return (ours, None);
        }
        let kept = s.touched.get(&pid).filter(|t| t.1 > clock::now());
        if kept.is_some_and(|t| !ears::switched_since(t.0)) {
            return (None, (s.last != 0).then_some(s.last));
        }
        s.last = window;
        (None, None)
    });
    CAME.notify_all();
    let back = back.or_else(|| ours.and_then(window_of));
    // What had it may be gone, and then nothing was in front but the desktop.
    let back = back.map(|b| if desk::app_of(b) == 0 { desk::shell() } else { b });
    if let Some(back) = back.filter(|b| desk::app_of(*b) != pid) {
        ask_for(back);
    }
}

/// An app was opened for an agent, and Windows gives a new one the front. It goes back to the window that
/// had it, now or when the app's own comes up.
pub(crate) fn opened(pid: u32, theirs: Option<isize>, since: u64) {
    let Some(theirs) = theirs.filter(|w| desk::app_of(*w) != pid) else { return };
    state(|s| {
        s.touched.insert(pid, (since, clock::now() + quirks::LATE));
        s.last = theirs;
        s.opened.insert(pid, (theirs, since));
    });
    if desk::front().is_some_and(|w| desk::app_of(w) == pid) && !ears::switched_since(since) {
        to_front(theirs);
    }
}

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
    let (pid, front) = (desk::app_of(window), desk::front());
    if !state(|s| s.kept(pid)) || front.is_some_and(|w| desk::app_of(w) == pid) {
        return;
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
/// in front goes back: a list onto its app, and the app itself right behind the one in front.
pub(crate) fn reordered() {
    let Some(front) = desk::front().filter(|f| !always_on_top(*f)) else { return };
    let theirs = desk::app_of(front);
    let kept: Vec<(u32, Vec<isize>)> = state(|s| {
        let mine = |(pid, t): &(&u32, &(u64, Moment))| {
            **pid != theirs && t.1 > clock::now() && !ears::switched_since(t.0)
        };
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

/// What lies behind such a window becomes one itself.
fn always_on_top(window: isize) -> bool {
    // SAFETY: takes a handle and a number.
    unsafe { GetWindowLongPtrW(at(window), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

/// Whether a window is one that an app has opened over the person's while something is done in it.
pub(crate) fn came_over(window: isize, theirs: isize) -> bool {
    let pid = desk::app_of(window);
    let new = |s: &mut State| s.kept(pid) && !s.above.get(&pid).is_some_and(|a| a.contains(&window));
    pid != 0 && pid != desk::app_of(theirs) && state(new)
}

/// Lays a window right behind another. It waits for no app.
pub(crate) fn lay(window: isize, behind: isize) {
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
    // SAFETY: handles and numbers.
    let _ = unsafe { SetWindowPos(at(window), Some(at(behind)), 0, 0, 0, 0, how) };
}

/// Keeps an app's windows from coming forward by themselves while something is done in them.
pub(crate) fn hush(pid: u32, windows: &[Win]) {
    let end = clock::now() + quirks::HUSH;
    let above: Vec<isize> = {
        let front = desk::front();
        let before = desk::windows().into_iter().take_while(|w| Some(w.handle) != front);
        before.filter(|w| desk::app_of(w.handle) == pid).map(|w| w.handle).collect()
    };
    state(|s| {
        if !s.kept(pid) {
            s.above.insert(pid, above);
        }
        // Not every change is announced: when the app in front quits, there may be none in front for a while.
        let lent = matches!(s.record.front().by, Who::Us(_));
        let front = desk::front().filter(|w| !lent && !s.kept(desk::app_of(*w)));
        s.last = front.unwrap_or(s.last);
        s.touched.insert(pid, (ears::tick(), clock::now() + quirks::LATE));
    });
    clicks::watch();
    let mut held = lock(&HELD);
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
        held = match next {
            Some(end) => MORE.wait_timeout(held, clock::left(end)).unwrap_or_else(PoisonError::into_inner).0,
            None => MORE.wait(held).unwrap_or_else(PoisonError::into_inner),
        };
    }
}
