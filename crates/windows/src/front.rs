//! The front: lent to an app for a moment, given back, and kept from apps that take it by themselves.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, PoisonError};

use engine::hands::{Moment, Ticket};
use engine::record::{Front, FrontRecord, Who};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
};

use crate::desk::{self, at};
use crate::{clicks, clock, ears, held, lock, order, quirks};

#[derive(Default)]
pub(crate) struct State {
    /// Who is in front, by the system's reports. The rules are the engine's.
    record: FrontRecord,
    /// The window last in front that nobody of ours put there.
    last: isize,
    /// The app in front, and until when each other one was.
    now: u32,
    until: HashMap<u32, u64>,
    /// Apps something was done in, by whose permit, and until when they are kept back.
    pub(crate) touched: HashMap<u32, (Ticket, Moment)>,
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
    held::lift(pid);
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
            Some(now) if !desk::choosing() => break now,
            _ => std::thread::park_timeout(quirks::UNANNOUNCED),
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

/// This window is in front. If it is there by our doing, and not because the person called it, the record says
/// whom to bring back.
pub(crate) fn came(window: isize, when: Moment) {
    let pid = desk::app_of(window);
    if pid == 0 {
        return;
    }
    let called = ears::since_called();
    let (back, went) = state(|s| {
        if s.now != pid {
            let before = std::mem::replace(&mut s.now, pid);
            s.until.insert(before, ears::tick());
        }
        // One that has ended leaves the front to whoever the system puts there, not to the person's choice.
        if let Some(gone) = s.record.front().app.filter(|a| *a != u64::from(pid) && !ears::runs(*a as u32)) {
            s.record.ended(gone, when);
        }
        let back = s.record.came(pid.into(), when, called);
        let front = s.record.front();
        if back.is_some() {
            // It may come once more, as when a dialog opens after a menu.
            if let Some((ticket, end)) = s.touched.get(&pid).filter(|t| t.1 > clock::now()) {
                s.record.behind(pid.into(), *ticket, *end);
            }
            return (back, false);
        }
        if matches!(front.by, Who::Us(_)) && front.theirs != Some(pid.into()) {
            return (None, false);
        }
        // The person went there, so it is let go at once.
        let went = s.touched.remove(&pid).is_some_and(|t| t.1 > clock::now());
        s.last = window;
        (None, went)
    });
    CAME.notify_all();
    if went {
        held::lift(pid);
        order::raise(window);
    }
    let back = back.map(back_to);
    // What had it may be gone, and then nothing was in front but the desktop.
    let back = back.map(|b| if desk::app_of(b) == 0 { desk::shell() } else { b });
    if let Some(back) = back.filter(|b| desk::app_of(*b) != pid) {
        ask_for(back);
    }
}

/// An app was opened for an agent, and Windows gives a new one the front. It goes back to the window that
/// had it, now or when the app's own comes up.
pub(crate) fn opened(pid: u32, theirs: Option<isize>, since: u64, ticket: Ticket) {
    let Some(theirs) = theirs.filter(|w| desk::app_of(*w) != pid) else { return };
    state(|s| {
        keep_behind(s, pid, ticket);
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
    // With nobody there no key can go astray, and it would keep the screen from locking. And while they
    // choose with Alt+Tab, it is the list that brings their choice forward: a move of ours just before that
    // would take the right from it, and the list would stay.
    let busy = desk::choosing() || ears::holding();
    if !may || busy || ears::since_touched() > there() {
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

/// What an app does within this time is by our doing, unless the person calls it.
fn keep_behind(s: &mut State, pid: u32, ticket: Ticket) {
    let end = clock::now() + quirks::LATE;
    s.touched.insert(pid, (ticket, end));
    s.record.behind(pid.into(), ticket, end);
}

/// Opening a menu to read it, or a window that was minimised, needs no permit.
pub(crate) const READING: Ticket = Ticket(u64::MAX);

/// Something is about to be done in an app: if it comes forward by itself after that, it is sent back.
pub(crate) fn watch(pid: u32, ticket: Ticket) {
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
        keep_behind(s, pid, ticket);
    });
    if by("mark") {
        held::hold(pid, &desk::windows_of(pid, false));
    }
    if by("lock") {
        lock_it();
    }
}

/// Measuring only: which of the two is used.
fn by(what: &str) -> bool {
    std::env::var("HOLD").is_ok_and(|h| h == what || h == "both")
}

fn there() -> std::time::Duration {
    if std::env::var("HOLD").is_ok_and(|h| h == "none5") { std::time::Duration::from_secs(5) } else { quirks::THERE }
}

static UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn lock_it() {
    use std::sync::atomic::Ordering::SeqCst;
    use windows::Win32::UI::WindowsAndMessaging::{LSFW_LOCK, LSFW_UNLOCK, LockSetForegroundWindow};
    // SAFETY: takes a number.
    let ask = || unsafe { LockSetForegroundWindow(LSFW_LOCK) }.is_ok();
    let _ = ask() || ears::since_touched() <= quirks::THERE && clicks::moved_by_nothing() && ask();
    let end = ears::tick() + 600;
    UNTIL.store(end, SeqCst);
    std::thread::spawn(move || {
        std::thread::park_timeout(std::time::Duration::from_millis(600));
        if UNTIL.load(SeqCst) == end {
            // SAFETY: takes a number.
            let _ = unsafe { LockSetForegroundWindow(LSFW_UNLOCK) };
        }
    });
}

pub(crate) fn clicked(window: isize) {
    drop(std::thread::spawn(move || {
        if held::is_held(window) {
            ask_for(window);
        }
    }));
}
