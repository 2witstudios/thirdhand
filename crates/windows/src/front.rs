//! The front: lent to an app for a moment, given back, and kept from apps that take it by themselves.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use engine::hands::{Moment, Ticket};
use engine::record::{Front, FrontRecord, Who};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
};

use crate::choice::{self, Left, Lent, put_back};
use crate::desk::{self, at};
use crate::{clicks, clock, ears, held, lock, look, order, quirks};

#[derive(Default)]
pub(crate) struct State {
    /// Who is in front, by the system's reports. The rules are the engine's.
    pub(crate) record: FrontRecord,
    /// The window last in front that nobody of ours put there.
    last: isize,
    /// The app in front, and until when each other one was.
    pub(crate) now: u32,
    pub(crate) until: HashMap<u32, u64>,
    /// How often an app was sent back or lent the front so far.
    pub(crate) turns: u64,
    /// What the person did while an app was lent the front, or just after.
    pub(crate) lent: Lent,
    /// The app that came with a click we may still hear of, and until when that is waited for.
    clicked: Option<(u32, Moment)>,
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
pub(crate) fn ask_for(window: isize) {
    held::let_go();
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
        // To join can take as long as that app hangs, and the person may have gone on.
        if !is_front(front) {
            return;
        }
        let _ = BringWindowToTop(at(window));
        let _ = SetForegroundWindow(at(window));
    }
}

/// Brings a window forward, and sees that it came.
pub(crate) fn to_front(window: isize) -> bool {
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

/// The app in front, if the record has another.
pub(crate) fn unnoted() -> Option<u32> {
    let app = desk::app_of(desk::front()?);
    (state(|s| s.record.front().app) != Some(app.into())).then_some(app)
}

/// Reads the system, in case a report is missing.
pub(crate) fn afresh() {
    afresh_since(clock::now());
}

/// The same for what may have been so since then.
pub(crate) fn afresh_since(when: Moment) {
    while let Some(window) = desk::front() {
        if came(window, when) {
            return;
        }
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
    state(|s| {
        s.turns += 1;
        s.lent = Lent::to(pid);
        let _ = desk::windows_key();
        s.record.borrowing(pid.into(), ticket);
    });
    if desk::front().is_some_and(|w| desk::app_of(w) == pid) {
        return true;
    }
    let came = to_front(window);
    clock::trace(&format!("the front: lent, it came {came}"));
    if !came {
        // It may still come, once it wakes.
        look::out(engine::record::WAKES);
    }
    came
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
        clock::trace("the front: given back");
        put_back(window, false);
    }
    // It may come once more, and its window was just the active one.
    look::out(engine::record::SETTLES);
}

/// Sees that a window that was just put back on the screen stays behind. Its app may bring it forward a
/// moment later.
pub(crate) fn keep_back(pid: u32, window: isize, theirs: Option<isize>) {
    let Some(theirs) = theirs.filter(|w| desk::app_of(*w) != pid) else { return };
    if ears::until(pid, quirks::RESTORED, || is_front(window)) {
        put_back(theirs, true);
    }
}

/// The system reports that this window came to the front. Such a report can come some 15 ms before it is so,
/// and one of a try that Windows refused comes too. Taking the front back before it is gone does nothing,
/// and nobody would look again: so this waits until it is true. Only that the person's own app is back is
/// noted at once. If that were missed, an app coming forward right after would seem to have been there all along.
pub(crate) fn reported(window: isize, when: Moment) {
    let pid = desk::app_of(window);
    if came(window, when) {
        return;
    }
    let there = move || desk::front().filter(|w| pid != 0 && desk::app_of(*w) == pid);
    std::thread::spawn(move || {
        if ears::until(pid, quirks::FRONT, || there().is_some()) {
            afresh();
        }
    });
}

/// This window is in front. If it is there by our doing, and not because the person called it, the record says
/// whom to bring back. False if it isn't there, or no more: noting that over a newer change would leave the app
/// that came last in front, as nobody would look again.
fn came(window: isize, when: Moment) -> bool {
    let pid = desk::app_of(window);
    // From a list of apps, the taskbar or the start menu they go on to what they want, and that is what they
    // called.
    if pid == 0 || desk::is_launcher(window) {
        state(|s| s.lent.opened(window, false));
        return true;
    }
    if click_awaited(pid, window) {
        return true;
    }
    if state(|s| s.lent.came(pid)) {
        choice::read(pid);
        return true;
    }
    // What they left without this app doesn't call it.
    let left = state(|s| s.lent.left(pid));
    let called = if left.is_some() { Duration::MAX } else { ears::since_called() };
    let noted = state(|s| {
        // Asked while nobody else can note anything. That the person's own app was back counts even if it is over.
        if !is_front(window) && s.record.front().theirs != Some(pid.into()) {
            return None;
        }
        if s.now != pid {
            let before = std::mem::replace(&mut s.now, pid);
            s.until.insert(before, ears::tick());
        }
        // One that has ended leaves the front to whoever the system puts there, not to the person's choice. But if that
        // was a while ago, their own app has been back since, reported or not.
        if let Some(gone) = s.record.front().app.filter(|a| *a != u64::from(pid) && !ears::runs(*a as u32)) {
            let long = desk::ended(gone as u32) + (quirks::FRONT.as_millis() as u64) < ears::tick();
            if let Some(own) = s.record.front().theirs.filter(|own| long && *own != gone) {
                let _ = s.record.came(own, Moment(when.0.saturating_sub(quirks::FRONT)), called);
            }
            s.record.ended(gone, when);
        }
        let back = s.record.came(pid.into(), when, called);
        let front = s.record.front();
        if back.is_some() {
            // It may come once more, as when a dialog opens after a menu.
            if let Some((ticket, end)) = s.touched.get(&pid).filter(|t| t.1 > clock::now()) {
                s.record.behind(pid.into(), *ticket, *end);
            }
            return Some((back, false));
        }
        if matches!(front.by, Who::Us(_)) && front.theirs != Some(pid.into()) {
            return Some((None, false));
        }
        // The person went there, so it is let go at once.
        let went = s.touched.remove(&pid).is_some_and(|t| t.1 > clock::now());
        s.last = window;
        Some((None, went))
    });
    clock::trace(&format!("came {pid} called {called:?} noted {noted:?}"));
    let Some((back, went)) = noted else { return false };
    let back = back.filter(|_| left != Some(Left::Unclear));
    CAME.notify_all();
    if went {
        order::raise(window);
    }
    // What had it may be gone, and then nothing was in front but the desktop.
    let back = back.map(back_to).map(|b| if desk::app_of(b) == 0 { desk::shell() } else { b });
    if let Some(back) = back.filter(|b| desk::app_of(*b) != pid) {
        clock::trace("the front: an app came by itself and is sent back");
        // Before anything else can be done with the front.
        let turn = state(|s| {
            s.turns += 1;
            s.turns
        });
        ask_for(back);
        drop(std::thread::spawn(move || see_it_back(pid, back, turn)));
    }
    true
}

/// Whether an app that would be sent back may have been clicked just now. The front changes at once, and we hear of the click
/// up to 63 ms after it. So if a button is down over it, or was, that is waited for, and then the app is noted.
fn click_awaited(pid: u32, window: isize) -> bool {
    let now = clock::now();
    if let Some((_, until)) = state(|s| s.clicked.filter(|c| c.0 == pid)) {
        return now < until;
    }
    let new = state(|s| s.kept(pid) && s.now != pid);
    if !new || !desk::mouse_button() || clicks::under_the_pointer().1 != window {
        return false;
    }
    let since = ears::tick();
    state(|s| s.clicked = Some((pid, now + quirks::HEARD)));
    drop(std::thread::spawn(move || {
        ears::until(pid, quirks::HEARD, || ears::switched_since(since));
        state(|s| s.clicked = Some((pid, clock::now())));
        afresh();
        state(|s| s.clicked = None);
    }));
    true
}

/// An app can come twice at once. That the person's own was there in between, or that the app came again, isn't
/// always reported, and it would stay. So for a moment it is looked at whether it is gone, unless the person
/// calls it or something else is done with the front.
fn see_it_back(pid: u32, to: isize, turn: u64) {
    let (since, end) = (ears::tick(), clock::now() + quirks::FRONT);
    while !clock::left(end).is_zero() {
        std::thread::park_timeout(quirks::UNANNOUNCED);
        if ears::switched_since(since) || state(|s| s.turns) != turn {
            return;
        }
        if desk::front().is_some_and(|w| desk::app_of(w) == pid) {
            if desk::choosing() {
                return put_back(to, false);
            }
            ask_for(to);
        } else {
            afresh();
        }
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
        put_back(theirs, true);
    }
}

/// What an app does within this time is by our doing, unless the person calls it.
fn keep_behind(s: &mut State, pid: u32, ticket: Ticket) {
    look::out(quirks::LATE);
    let end = clock::now() + quirks::LATE;
    s.touched.insert(pid, (ticket, end));
    s.record.behind(pid.into(), ticket, end);
}

/// Opening a menu to read it, or a window that was minimised, needs no permit.
pub(crate) const READING: Ticket = Ticket(u64::MAX);

/// Something is about to be done in an app: if it comes forward by itself after that, it is sent back.
pub(crate) fn watch(pid: u32, ticket: Ticket) {
    // Whose the front is decides whether the app is sent back, and not every change was reported.
    afresh();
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
    held::hold(pid);
}
