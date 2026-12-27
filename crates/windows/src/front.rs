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
    /// How often an app was sent back or lent the front so far.
    turns: u64,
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

static TOLD: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Kept in memory, and written by another thread only once an app that ended is found in the record.
pub(crate) fn trace(words: String) {
    let writes = words.starts_with("ENDED");
    lock(&TOLD).push(format!("{} {words}\n", ears::tick()));
    if writes {
        drop(std::thread::spawn(|| {
            use std::io::Write;
            std::thread::park_timeout(quirks::MISSED);
            let all: String = lock(&TOLD).drain(..).collect();
            let path = std::env::temp_dir().join("thirdhand-came.txt");
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(path) {
                let _ = f.write_all(all.as_bytes());
            }
        }));
    }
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
    held::let_go();
    trace(format!("ASK for {} of {}", window, desk::app_of(window)));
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
    while let Some(window) = desk::front() {
        if came(window, clock::now()) {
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
        s.record.borrowing(pid.into(), ticket);
    });
    if desk::front().is_some_and(|w| desk::app_of(w) == pid) {
        return true;
    }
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
        put_back(window, false);
    }
}

/// Asks for the person's window: at once, and if wanted sees that it came, or once they have chosen one.
fn put_back(window: isize, sees: bool) {
    // The start menu may be just coming up, and then nothing is in front.
    let opening = || desk::front().is_none() && ears::since_called() < quirks::FRONT;
    if desk::choosing() || desk::in_a_launcher() || opening() {
        let turn = state(|s| s.turns);
        drop(std::thread::spawn(move || after_the_choice(window, turn)));
    } else if sees {
        to_front(window);
    } else {
        ask_for(window);
    }
}

/// The person is just choosing a window with Alt+Tab, and what they choose goes before what they had. To ask for
/// the front while the list is up closes it, and they would be back where they were. If they choose the app
/// that the front was lent to, it is theirs. If they chose nothing, the front is given back. The same goes for the
/// start menu, the taskbar and all else of Windows' own that they open: what they type is for that. After those, the
/// lent app is theirs only if they clicked in it: they may have closed what they opened with a click, too.
fn after_the_choice(window: isize, turn: u64) {
    let (lent, mut listed) = (state(|s| s.record.front().app), false);
    let mut shown = None;
    let ours = || state(|s| s.turns) == turn;
    // Between the list and what they chose, the app before can be there once more.
    while ours()
        && (desk::choosing()
            || desk::in_a_launcher()
            || desk::front().is_none()
            || shown.is_some_and(|at| clock::now().since(at) < quirks::CHOSEN))
    {
        if desk::listed() || desk::in_a_launcher() {
            (listed, shown) = (listed || desk::listed(), Some(clock::now()));
        }
        std::thread::park_timeout(quirks::UNANNOUNCED);
    }
    let there = desk::front().map(desk::app_of).filter(|app| Some(u64::from(*app)) == lent);
    let Some(app) = there.filter(|_| ours()) else { return };
    if listed && !ears::escaped() || ears::clicked_last(app) {
        // Read as if for the first time: whoever is there is the person's.
        missed();
    } else {
        ask_for(window);
    }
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
        return true;
    }
    let called = ears::since_called();
    let noted = state(|s| {
        // Asked while nobody else can note anything. That the person's own app was back counts even if it is over.
        if !is_front(window) && s.record.front().theirs != Some(pid.into()) {
            return None;
        }
        if s.now != pid {
            let before = std::mem::replace(&mut s.now, pid);
            s.until.insert(before, ears::tick());
        }
        // One that has ended leaves the front to whoever the system puts there, not to the person's choice.
        let was = s.record.front();
        if let Some(gone) = s.record.front().app.filter(|a| *a != u64::from(pid) && !ears::runs(*a as u32)) {
            trace(format!("ENDED {gone}, {} ms ago", ears::tick().saturating_sub(desk::ended(gone as u32))));
            let long = desk::ended(gone as u32) + (quirks::FRONT.as_millis() as u64) < ears::tick();
            if let Some(own) = s.record.front().theirs.filter(|own| long && *own != gone) {
                let _ = s.record.came(own, Moment(when.0.saturating_sub(quirks::FRONT)), called);
            }
            s.record.ended(gone, when);
        }
        let back = s.record.came(pid.into(), when, called);
        let front = s.record.front();
        trace(format!("came {pid} called {called:?} back {back:?} was {was:?} is {front:?}"));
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
    let Some((back, went)) = noted else { return false };
    CAME.notify_all();
    if went {
        order::raise(window);
    }
    let back = back.map(back_to);
    // What had it may be gone, and then nothing was in front but the desktop.
    let back = back.map(|b| if desk::app_of(b) == 0 { desk::shell() } else { b });
    if let Some(back) = back.filter(|b| desk::app_of(*b) != pid) {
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
    // Windows grants the right to one program at a time, and the app in front and the desktop have it
    // anyway: so nothing is left with us that would have to be given back.
    // SAFETY: takes a number.
    let theirs = || unsafe { AllowSetForegroundWindow(desk::holder(front)) }.is_ok();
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
