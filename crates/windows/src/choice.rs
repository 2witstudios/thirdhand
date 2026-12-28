//! What the person chooses while an app is lent the front, or just after: with a list of windows, on the taskbar, or with
//! a click in the app itself. It goes by what was seen, and never by how long ago that was.

use std::sync::Mutex;

use engine::hands::Moment;
use engine::record::TOUCHED;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_ESCAPE, VK_LWIN, VK_RWIN};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::front::{afresh, ask_for, missed, state, to_front};
use crate::{clock, desk, ears, lock, quirks, uia};

/// What the person did last.
#[derive(Clone, Copy)]
struct Last {
    /// The app they clicked in, unless they have pressed a key since.
    clicked: u32,
    /// Where they clicked, if that was on the taskbar.
    taskbar: Option<(i32, i32)>,
    /// Whether it was Escape or the Windows key. Both leave what is open without a choice.
    escaped: bool,
}

static LAST: Mutex<Last> = Mutex::new(Last { clicked: 0, taskbar: None, escaped: false });

/// They clicked there.
pub(crate) fn clicked(window: isize, spot: (i32, i32)) {
    // The preview above it and the windows of folders are Explorer's too.
    let taskbar = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&desk::class(window).as_str());
    let taskbar = taskbar.then_some(spot);
    *lock(&LAST) = Last { clicked: desk::app_of(window), taskbar, escaped: false };
}

/// They pressed a key, or let go of it.
pub(crate) fn pressed(key: VIRTUAL_KEY, up: bool) {
    let mut last = lock(&LAST);
    // In Win+1 the Windows key goes up last, and that leaves nothing.
    let escaped = if up { last.escaped } else { [VK_LWIN, VK_RWIN, VK_ESCAPE].contains(&key) };
    *last = Last { clicked: 0, taskbar: None, escaped };
}

/// Whether an app got the last of what they did.
pub(crate) fn clicked_last(pid: u32) -> bool {
    lock(&LAST).clicked == pid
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
        // Their click can come just as we give the front back. Then their own app is there first, and what they clicked
        // comes after it. But what they did there a while ago is over, and called nothing that comes now.
        if self.over && (lock(&LAST).taskbar.is_none() || !just_now()) {
            (self.seen, self.chosen) = (None, None);
        }
        self.seen.is_some() && self.chosen.is_none()
    }

    pub(crate) fn chosen(&self, pid: u32) -> Option<bool> {
        self.chosen.filter(|_| self.pid == pid)
    }
}

/// Whether they have just done something that can bring an app forward.
fn just_now() -> bool {
    ears::since_called() < TOUCHED
}

/// The app that was lent the front came after one of Windows' own surfaces. The app isn't noted before it is known whether
/// they chose it there. The taskbar is asked for that, so it isn't done on the thread that hears the person.
pub(crate) fn read(pid: u32) {
    if state(|s| std::mem::replace(&mut s.lent.reading, true)) {
        return;
    }
    drop(std::thread::spawn(move || {
        settle();
        if desk::front().is_some_and(|w| desk::app_of(w) == pid) {
            chose(pid);
        }
        state(|s| s.lent.reading = false);
        afresh();
    }));
}

/// The app that came with something of theirs we may still hear of, and until when that is waited for.
static AWAITED: Mutex<Option<(u32, Moment)>> = Mutex::new(None);

/// Whether an app that would be sent back may have been called just now. The front changes at once, and we hear of their click
/// or key up to 63 ms after it. So if Windows had something of theirs that we haven't heard, that is waited for, and then the
/// app is noted.
pub(crate) fn awaited(pid: u32) -> bool {
    let now = clock::now();
    let mut awaited = lock(&AWAITED);
    if let Some((_, until)) = awaited.filter(|a| a.0 == pid) {
        return now < until;
    }
    if !state(|s| s.kept(pid) && s.now != pid) || !ears::unheard() {
        return false;
    }
    *awaited = Some((pid, now + quirks::HEARD));
    drop(std::thread::spawn(move || {
        let heard = ears::until(pid, quirks::HEARD, || !ears::unheard());
        clock::trace(&format!("WAITED {:?} for {pid}, heard {heard}", clock::now().since(now)));
        *lock(&AWAITED) = Some((pid, clock::now()));
        afresh();
        *lock(&AWAITED) = None;
    }));
    true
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
    settle();
    let (now, lent) = state(|s| (s.turns, s.lent));
    let goes = match desk::front().map(desk::app_of) {
        _ if now != turn => false,
        // The lent app can have closed its window.
        None => lent.seen.is_none(),
        // They can have chosen another window of their own app.
        Some(app) => app != theirs && Some(u64::from(app)) == before && !chose(app),
    };
    if goes {
        ask_for(window);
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
    let (lent, last, now) = (state(|s| s.lent), *lock(&LAST), just_now());
    if let Some(chosen) = lent.chosen(app) {
        return chosen;
    }
    let seen = lent.seen.filter(|_| lent.pid == app);
    let chosen = last.clicked == app
        || seen.is_some_and(|seen| how(desk::is_list(seen), last.escaped, now, last.taskbar.map(uia::id_at)));
    clock::trace(&format!("CHOSE {app}: {chosen}, {}", said()));
    if seen.is_some() {
        state(|s| s.lent.chosen = Some(chosen));
    }
    if chosen {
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

pub(crate) fn said() -> String {
    let (l, s) = (*lock(&LAST), state(|s| s.lent));
    let seen = s.seen.map(desk::class);
    format!("last: clicked {} taskbar {:?} escaped {}; lent {} seen {seen:?} over {} chosen {:?}", l.clicked, l.taskbar, l.escaped, s.pid, s.over, s.chosen)
}

#[cfg(test)]
#[path = "../tests/unit/choice.rs"]
mod tests;
