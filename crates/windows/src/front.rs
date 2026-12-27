//! The front: lent to an app for a moment, given back, and kept from apps that take it by themselves.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, Once, PoisonError};

use engine::hands::{Moment, Ticket};
use engine::record::{Front, FrontRecord, Who};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, GWL_EXSTYLE, GetWindowLongPtrW, IsIconic, SW_RESTORE,
    SetForegroundWindow, SetWindowLongPtrW, ShowWindowAsync, WS_EX_NOACTIVATE,
};

use crate::desk::{self, Win, at};
use crate::{clicks, clock, ears, lock, order, quirks};

#[derive(Default)]
pub(crate) struct State {
    /// Who is in front, by the system's reports. The rules are the engine's.
    record: FrontRecord,
    /// The window last in front that nobody of ours put there.
    last: isize,
    /// The app in front, and until when each other one was.
    now: u32,
    until: HashMap<u32, u64>,
    /// Apps something was done in, and until when they are kept back.
    pub(crate) touched: HashMap<u32, (u64, Moment)>,
    /// Their windows that lay over the one in front before that, which is nobody's fault.
    pub(crate) above: HashMap<u32, Vec<isize>>,
    /// Apps opened for an agent, what was in front then, and since when.
    pub(crate) opened: HashMap<u32, (isize, u64)>,
}

impl State {
    /// Whether an app is one that is kept back.
    pub(crate) fn kept(&self, pid: u32) -> bool {
        self.touched.get(&pid).is_some_and(|t| t.1 > clock::now())
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// Rings at each change of the front.
static CAME: Condvar = Condvar::new();

pub(crate) fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(lock(&STATE).get_or_insert_default())
}

fn is_front(window: isize) -> bool {
    desk::front() == Some(window)
}

/// The window in front, or the last one that was: for some 100 ms after a window has gone, Windows may have
/// none in front.
pub(crate) fn theirs() -> Option<isize> {
    desk::front().or_else(|| Some(state(|s| s.last)).filter(|w| desk::shown(*w)))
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

/// Where the front goes back to. If the person has closed what had it, that is the desktop: Windows would
/// leave it with the agent's app, and what they type next would go there.
fn back_to(run: u64) -> isize {
    window_of(run).unwrap_or_else(desk::shell)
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

/// An app has answered, so it isn't hanging.
pub(crate) fn answered(run: u64) {
    state(|s| s.record.answered(run, clock::now()));
}

/// Asks for the front to go back. Waits for nobody.
pub(crate) fn give_back() {
    afresh();
    let back = state(|s| s.record.giving_back(clock::now()));
    let lent = state(|s| matches!(s.record.front().by, Who::Us(_)));
    if let Some(window) = back.and_then(|run| if lent { Some(back_to(run)) } else { window_of(run) }) {
        if desk::choosing() {
            drop(std::thread::spawn(move || after_the_choice(window)));
        } else {
            ask_for(window);
        }
    }
}

/// The person is just choosing a window with Alt+Tab, and what they choose goes before what they had. Only if
/// the front stays with the app it was lent to is it given back.
fn after_the_choice(window: isize) {
    let lent = state(|s| s.record.front().app);
    let now = loop {
        match desk::front() {
            Some(now) => break now,
            None => std::thread::park_timeout(quirks::UNANNOUNCED),
        }
    };
    if Some(u64::from(desk::app_of(now))) == lent {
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

/// The system reports that this window came to the front. Such a report can come some 15 ms before it is so,
/// and one of a try that Windows refused comes too. Taking the front back before it is gone does nothing,
/// and nobody would look again: so this waits until it is true. Only that the person's own app is back is
/// noted at once. If that were missed, an app coming forward right after would seem to have been there all along.
pub(crate) fn reported(window: isize, when: Moment) {
    let pid = desk::app_of(window);
    if is_front(window) || state(|s| s.record.front().theirs == Some(pid.into())) {
        return came(window, when);
    }
    let there = move || desk::front().filter(|w| pid != 0 && desk::app_of(*w) == pid);
    std::thread::spawn(move || {
        if ears::until(pid, quirks::FRONT, || there().is_some()) {
            afresh();
        }
    });
}

/// This window is in front. An app that something was done in, and that neither we nor
/// the person brought forward, is sent back to where it was.
pub(crate) fn came(window: isize, when: Moment) {
    let pid = desk::app_of(window);
    if pid == 0 {
        return;
    }
    let idle = ears::idle();
    let (ours, back, went) = state(|s| {
        if s.now != pid {
            let before = std::mem::replace(&mut s.now, pid);
            s.until.insert(before, ears::tick());
        }
        let ours = s.record.came(pid.into(), when, idle);
        let front = s.record.front();
        if matches!(front.by, Who::Us(_)) && front.theirs != Some(pid.into()) || ours.is_some() {
            return (ours, None, false);
        }
        let kept = s.touched.get(&pid).filter(|t| t.1 > clock::now());
        if kept.is_some_and(|t| !ears::switched_since(t.0)) {
            return (None, (s.last != 0).then_some(s.last), false);
        }
        // The person went there, so it is let go at once.
        let went = kept.is_some();
        if went {
            s.touched.remove(&pid);
        }
        s.last = window;
        (None, None, went)
    });
    CAME.notify_all();
    if went {
        lift(|p| p == pid);
        order::raise(window);
    }
    let back = back.or_else(|| ours.map(back_to));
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

/// Takes back the right to come forward from an app that has just been in front or was clicked in. It keeps
/// that until the person next uses the keyboard, and Chrome comes forward by itself when its page is given
/// the focus: if another window has taken the front meanwhile, what the person types next would go into the
/// page. Only then, as this would also take the right from an app the person has just started.
pub(crate) fn no_more(pid: u32) {
    let may = state(|s| {
        // Any app may have been in front before we began to listen.
        let until = s.until.get(&pid).copied().unwrap_or_else(ears::began);
        s.now != pid && (ears::clicked_last(pid) || !ears::touched_since(until))
    });
    let Some(front) = desk::front() else { return };
    // With nobody there no key can go astray, and it would keep the screen from locking.
    if !may || ears::since_touched() > quirks::THERE {
        return;
    }
    // Windows grants the right to one program at a time, and the app in front has it anyway: so nothing is
    // left with us that would have to be given back.
    // SAFETY: takes a number.
    let theirs = || unsafe { AllowSetForegroundWindow(desk::app_of(front)) }.is_ok();
    // It may be granted only by who has it, or who gave the last input: a move of the mouse by nothing. Not
    // noted as done: not every change of the front is reported, and the app may have been there again.
    let _ = theirs() || clicks::moved_by_nothing() && theirs();
}

/// Keeps an app's windows from coming forward by themselves while something is done in them.
pub(crate) fn hush(pid: u32, windows: &[Win]) {
    let end = clock::now() + quirks::HUSH;
    let above: Vec<isize> = {
        let (front, all) = (theirs(), desk::windows());
        let first = all.iter().position(|w| Some(w.handle) == front).unwrap_or(0);
        all[..first].iter().filter(|w| desk::app_of(w.handle) == pid).map(|w| w.handle).collect()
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

/// The person has clicked in this window. If it is kept from coming forward, their click doesn't bring it
/// either, so that is done here. On a thread of its own: a window that hangs would hold up what we hear.
pub(crate) fn clicked(window: isize) {
    drop(std::thread::spawn(move || {
        if lock(&HELD).iter().any(|h| h.window == window) {
            ask_for(window);
        }
    }));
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
