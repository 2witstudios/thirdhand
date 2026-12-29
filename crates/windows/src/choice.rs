//! What the person chooses while an app is lent the front, or just after: with a list of windows, on the taskbar, or with
//! a click in the app itself. It goes by what was seen, and never by how long ago that was.

use std::sync::Mutex;

use engine::hands::Moment;
use engine::record::TOUCHED;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_ESCAPE, VK_LWIN, VK_RWIN};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::front::{State, afresh, afresh_since, ask_for, missed, state, to_front};
use crate::{clicks, clock, desk, ears, lock, quirks, uia};

/// What the person did last.
#[derive(Clone, Copy)]
struct Last {
    /// The app they clicked in, unless they have pressed a key since.
    clicked: u32,
    /// The window of it, or none.
    window: isize,
    /// Where they clicked, if that was on the taskbar.
    taskbar: Option<(i32, i32)>,
    /// Whether it was Escape or the Windows key. Both leave what is open without a choice.
    escaped: bool,
    /// Whether it was the Windows key.
    windows: bool,
}

static LAST: Mutex<Last> =
    Mutex::new(Last { clicked: 0, window: 0, taskbar: None, escaped: false, windows: false });

/// The preview above it and the windows of folders are Explorer's too.
fn is_taskbar(window: isize) -> bool {
    ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&desk::class(window).as_str())
}

/// They clicked there.
pub(crate) fn clicked(window: isize, spot: (i32, i32)) {
    clock::trace(&format!("their click is heard, in window {window}, tick {}", ears::tick()));
    let taskbar = is_taskbar(window).then_some(spot);
    if taskbar.is_some() {
        // It can be in front and gone again before anybody sees it there.
        state(|s| s.lent.opened(window, clock::now()));
    }
    *lock(&LAST) = Last { clicked: desk::app_of(window), window, taskbar, escaped: false, windows: false };
}

/// They pressed a key, or let go of it.
pub(crate) fn pressed(key: VIRTUAL_KEY, up: bool) {
    let mut last = lock(&LAST);
    if up {
        // Whatever goes up last, it is what went down that did something.
        (last.clicked, last.window, last.taskbar) = (0, 0, None);
        return;
    }
    let windows = [VK_LWIN, VK_RWIN].contains(&key);
    *last = Last { clicked: 0, window: 0, taskbar: None, escaped: windows || key == VK_ESCAPE, windows };
}

/// Whether an app got the last of what they did.
pub(crate) fn clicked_last(pid: u32) -> bool {
    lock(&LAST).clicked == pid
}

/// The window they clicked in, if that was the last of what they did.
pub(crate) fn clicked_window() -> Option<isize> {
    Some(lock(&LAST).window).filter(|w| *w != 0)
}

/// The app that was lent the front last, and what the person did since.
#[derive(Clone, Copy, Default)]
pub(crate) struct Lent {
    pid: u32,
    since: Moment,
    /// Which of Windows' own surfaces was in front since.
    seen: Option<isize>,
    /// Another app was in front after it.
    over: bool,
    /// Whether they chose it there, once that is known. While somebody finds out, that is noted too.
    chosen: Option<bool>,
    reading: bool,
}

impl Lent {
    pub(crate) fn to(pid: u32) -> Lent {
        Lent { pid, since: clock::now(), ..Lent::default() }
    }

    /// One of Windows' own surfaces came to the front then.
    pub(crate) fn opened(&mut self, window: isize, when: Moment) {
        if when >= self.since {
            *self = Lent { seen: Some(window), over: false, chosen: None, ..*self };
        }
    }

    /// An app is. Whether it has to be found out first if they chose it.
    pub(crate) fn came(&mut self, pid: u32) -> bool {
        if self.pid != pid {
            self.over = true;
            return false;
        }
        self.again(*lock(&LAST), just_now());
        self.seen.is_some() && self.chosen.is_none()
    }

    /// It is in front again, noted or not. Their click can come just as we give the front back. Then their own app is there
    /// first, and what they clicked comes after it. But what they did there a while ago is over, and called nothing that
    /// comes now.
    fn again(&mut self, last: Last, now: bool) {
        if std::mem::take(&mut self.over) && (last.taskbar.is_none() || !now) {
            // The Windows key with a number shows nothing in between then. Without one, the start menu would be in front.
            (self.seen, self.chosen) = (None, (last.windows && now).then_some(true));
        }
    }

    pub(crate) fn chosen(&self, pid: u32) -> Option<bool> {
        self.chosen.filter(|_| self.pid == pid)
    }
}

/// Notes something of the lending that began then. If there was another since, that is over, and nothing is noted.
fn of(since: Moment, note: impl FnOnce(&mut Lent)) -> bool {
    state(|s| {
        let same = s.lent.since == since;
        if same {
            note(&mut s.lent);
        }
        same
    })
}

/// Whether they have just done something that can bring an app forward.
fn just_now() -> bool {
    ears::since_called() < TOUCHED
}

/// The app that was lent the front came after one of Windows' own surfaces. The app isn't noted before it is known whether
/// they chose it there. The taskbar is asked for that, so it isn't done on the thread that hears the person.
pub(crate) fn read(pid: u32) {
    let since = state(|s| (!std::mem::replace(&mut s.lent.reading, true)).then_some(s.lent.since));
    let Some(since) = since else { return };
    drop(std::thread::spawn(move || {
        settle();
        if desk::front().is_some_and(|w| desk::app_of(w) == pid) {
            chose(pid);
        }
        of(since, |l| l.reading = false);
        afresh();
    }));
}

/// The app that came with a click we may still hear of, since when it is there, and until when that is waited for.
static AWAITED: Mutex<Option<(u32, u64, Moment)>> = Mutex::new(None);

/// Whether a click made by then may still be heard of. All is heard in the order it was done. Windows' clock goes in steps of 16 ms.
/// So a click can be that much later than its time, or follow a move in the same step, and then it is heard soon after.
pub(crate) fn can_come(by: u64, heard: u64, now: u64) -> bool {
    let most = quirks::HEARD.as_millis() as u64;
    by >= heard && now.saturating_sub(by) < if by == heard { most / 2 } else { most + 16 }
}

/// Whether an app that would be sent back may have been clicked just now. The front changes at once, and we hear of it later. So
/// if something was done that we haven't heard of, with the pointer over any window of that app, that is waited for before the
/// app is noted, and nothing is returned. A question that is up comes first for a moment, also if they click in another window of its
/// app. Else it says since when the app is there: that isn't later for the wait, or a key of theirs right then would seem older.
pub(crate) fn click_awaited(pid: u32, when: Moment, at: u64) -> Option<u64> {
    let (now, since, last) = (clock::now(), ears::tick(), ears::last_input());
    let mut awaited = lock(&AWAITED);
    if let Some((_, first, until)) = awaited.filter(|a| a.0 == pid) {
        return (now >= until).then_some(first.min(at));
    }
    let goes = |s: &State| s.record.clone().came(pid.into(), when, ears::since_called()).is_some();
    let new = state(|s| s.kept(pid) && s.now != pid && goes(s));
    if !new || !ears::unheard(last) || desk::app_of(clicks::under_the_pointer().1) != pid {
        return Some(at);
    }
    *awaited = Some((pid, at, now + quirks::HEARD));
    clock::trace(&format!("a click is waited for, app {pid} at {at}"));
    drop(std::thread::spawn(move || {
        ears::until(pid, quirks::HEARD, || ears::switched_since(since) || !ears::unheard(last));
        *lock(&AWAITED) = Some((pid, at, clock::now()));
        // One that came in time is our doing, however late that is noted.
        afresh_since(when);
        *lock(&AWAITED) = None;
    }));
    None
}

/// Nothing is in front, and they have just done something that can bring the start menu up.
fn is_coming() -> bool {
    desk::front().is_none() && ears::since_called() < quirks::FRONT
}

/// Asks for the person's window: at once, and if wanted sees that it came, or once they have chosen one.
pub(crate) fn put_back(window: isize, sees: bool) {
    // The start menu may be just coming up, by a key we haven't heard of yet: then nothing is in front.
    let opening = desk::front().is_none();
    if opening || state(|s| s.lent.seen.is_some()) || desk::choosing() || desk::in_a_launcher() {
        let turn = state(|s| s.turns);
        drop(std::thread::spawn(move || after_the_choice(window, turn, opening)));
    } else if sees {
        to_front(window);
    } else {
        ask_for(window);
    }
}

/// The person is just choosing a window with Alt+Tab, and what they choose goes before what they had. To ask for
/// the front while the list is up closes it, and they would be back where they were. If they choose the app
/// that the front was lent to, it is theirs. If they chose nothing, the front is given back. The same goes for the
/// start menu, the taskbar and all else of Windows' own that they open: what they type is for that.
fn after_the_choice(window: isize, turn: u64, opening: bool) {
    let before = state(|s| s.record.front().app);
    let theirs = desk::app_of(window);
    if opening {
        ears::until(state(|s| s.lent.pid), quirks::HEARD, is_coming);
    }
    loop {
        settle();
        let (now, lent) = state(|s| (s.turns, s.lent));
        let there = desk::front().map(desk::app_of);
        let goes = match there {
            _ if now != turn => false,
            // The lent app can have closed its window.
            None => lent.seen.is_none(),
            // They can have chosen another window of their own app.
            Some(app) => app != theirs && Some(u64::from(app)) == before && !chose(app),
        };
        if !goes {
            return;
        }
        // To ask the taskbar takes a while. By now what they clicked there can be up, or the front be lent again: then once more.
        if desk::front().map(desk::app_of) == there && state(|s| s.turns) == turn {
            return ask_for(window);
        }
    }
}

/// Waits until they are done. Between the list and what they chose, the app before can be there once more. After the
/// Windows key the start menu may still be on its way. If the front is asked for then, it doesn't come, and Windows takes
/// it for open: the next press of the key brings nothing either. But the key may bring no menu, as in Win+E, so that is
/// waited for only so long.
fn settle() {
    let mut shown = state(|s| s.lent.seen).filter(|w| desk::is_list(*w)).map(|_| clock::now());
    while desk::choosing()
        || desk::in_a_launcher()
        || is_coming()
        || shown.is_some_and(|at| clock::now().since(at) < quirks::CHOSEN)
    {
        if desk::listed() || desk::in_a_launcher() {
            // SAFETY: takes nothing.
            let window = unsafe { GetForegroundWindow() }.0 as isize;
            state(|s| s.lent.opened(window, clock::now()));
            shown = Some(clock::now());
        }
        std::thread::park_timeout(quirks::UNANNOUNCED);
    }
}

/// Whether they chose the app that is in front after what they had open. Then it is theirs, for all who ask.
fn chose(app: u32) -> bool {
    let (last, now) = (*lock(&LAST), just_now());
    let lent = state(|s| {
        // That it is back may not be noted yet.
        if s.lent.pid == app {
            s.lent.again(last, now);
        }
        s.lent
    });
    if let Some(chosen) = lent.chosen(app) {
        return chosen;
    }
    let seen = lent.seen.filter(|_| lent.pid == app);
    // With a number, the Windows key brings what has that place on the taskbar. We never hear of the number, but the taskbar
    // is in front for a moment, and nobody clicked there. Without one, the start menu is.
    let number = last.windows && now && seen.is_some_and(is_taskbar);
    let list = number || seen.is_some_and(desk::is_list);
    let chosen = last.clicked == app
        || seen.is_some() && how(list, last.escaped && !number, now, last.taskbar.map(uia::id_at));
    let same = of(lent.since, |l| l.chosen = seen.map_or(l.chosen, |_| Some(chosen)));
    if chosen && same {
        // Read as if for the first time: whoever is there is the person's.
        missed();
    }
    chosen
}

/// The lent app is in front after a list of windows or another of Windows' own surfaces. Did they choose it? The last is
/// what Windows calls the part of the taskbar they clicked, if that was the last thing they did.
fn how(list: bool, escaped: bool, now: bool, part: Option<Option<String>>) -> bool {
    match part {
        _ if list && !escaped => true,
        // What comes long after the last thing they did comes by itself.
        _ if escaped || !now => false,
        // An app's button brings that app and no other: one that hangs or is only starting leaves the taskbar in front.
        Some(Some(id)) => id.starts_with("Appid: "),
        // Nobody can tell. To take away what they may have chosen is worse than to leave it.
        _ => true,
    }
}

#[cfg(test)]
#[path = "../tests/unit/choice.rs"]
mod tests;
