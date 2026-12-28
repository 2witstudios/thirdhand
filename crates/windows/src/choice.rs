//! What the person chooses while an app is lent the front, or just after: with a list of windows, on the taskbar, or with
//! a click in the app itself. It goes by what was seen, and never by how long ago that was.

use std::sync::Mutex;

use engine::hands::Moment;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_ESCAPE, VK_LWIN, VK_RWIN};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::front::{afresh, ask_for, missed, state, to_front};
use crate::{clock, desk, ears, lock, quirks, uia};

/// What the person did last.
#[derive(Clone, Copy)]
struct Last {
    /// The app they clicked in, unless they have pressed a key since.
    clicked: u32,
    /// Where they clicked.
    spot: (i32, i32),
    /// Whether it was Escape or the Windows key. Both leave what is open without a choice.
    escaped: bool,
}

static LAST: Mutex<Last> = Mutex::new(Last { clicked: 0, spot: (0, 0), escaped: false });

/// They clicked there.
pub(crate) fn clicked(window: isize, spot: (i32, i32)) {
    *lock(&LAST) = Last { clicked: desk::app_of(window), spot, escaped: false };
}

/// They pressed a key, or let go of it.
pub(crate) fn pressed(key: VIRTUAL_KEY, up: bool) {
    let was = up && lock(&LAST).escaped;
    *lock(&LAST) =
        Last { clicked: 0, spot: (0, 0), escaped: was || [VK_LWIN, VK_RWIN, VK_ESCAPE].contains(&key) };
}

/// Whether an app got the last of what they did.
pub(crate) fn clicked_last(pid: u32) -> bool {
    lock(&LAST).clicked == pid
}

/// The app that was lent the front last, and what the person did since.
#[derive(Clone, Copy, Default)]
pub(crate) struct Lent {
    pid: u32,
    /// Which of Windows' own surfaces was in front since.
    seen: Option<isize>,
    /// Another app was in front after it.
    over: bool,
    /// How they left that, once it is known. While somebody finds out, that is noted too.
    left: Option<Left>,
    reading: bool,
}

/// How they left it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Left {
    /// They chose this app.
    With,
    /// They chose nothing, or another.
    Without,
    /// Nobody can tell, so the app is left where it is.
    Unclear,
}

impl Lent {
    pub(crate) fn to(pid: u32) -> Lent {
        Lent { pid, ..Lent::default() }
    }

    /// One of Windows' own surfaces is in front.
    pub(crate) fn opened(&mut self, window: isize) {
        *self = Lent { seen: Some(window), over: false, left: None, ..*self };
    }

    /// An app is. Whether it has to be found out first if they chose it.
    pub(crate) fn came(&mut self, pid: u32) -> bool {
        if self.pid != pid {
            self.over = true;
            return false;
        }
        // Their click can come just as we give the front back. Then their own app is there first, and what they clicked
        // comes after it.
        if self.over && !on_the_taskbar(*lock(&LAST)) {
            (self.seen, self.left) = (None, None);
        }
        self.seen.is_some() && self.left.is_none()
    }

    pub(crate) fn left(&self, pid: u32) -> Option<Left> {
        self.left.filter(|_| self.pid == pid)
    }
}

fn on_the_taskbar(last: Last) -> bool {
    last.clicked != 0 && last.clicked == desk::process_of(desk::shell())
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
            left(pid);
        }
        state(|s| s.lent.reading = false);
        afresh();
    }));
}

/// The app that came with a click we may still hear of, and until when that is waited for.
static AWAITED: Mutex<Option<(u32, Moment)>> = Mutex::new(None);

/// Whether an app that would be sent back may have been clicked just now. The front changes at once, and we hear of the click
/// up to 63 ms after it. So if Windows had something of theirs that we haven't heard, that is waited for, and then the app is
/// noted. The button says nothing: it is up again after a short click.
pub(crate) fn click_awaited(pid: u32) -> bool {
    let now = clock::now();
    let mut awaited = lock(&AWAITED);
    if let Some((_, until)) = awaited.filter(|a| a.0 == pid) {
        return now < until;
    }
    if state(|s| s.kept(pid) && s.now != pid) {
        clock::trace(&format!("AWAITED {} for {pid}, called {:?} ago", ears::unheard(), ears::since_called()));
    }
    static OLD: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        let many = 10_000;
        let from = std::time::Instant::now();
        let n = (0..many).filter(|_| ears::unheard()).count();
        let one = from.elapsed() / many;
        let from = std::time::Instant::now();
        (0..many).for_each(|_| ears::cost());
        clock::trace(&format!("COST a look {one:?}, a key more {:?} ({n})", from.elapsed() / many));
        std::env::var("SIGN").is_ok_and(|s| s == "old")
    });
    let new = state(|s| s.kept(pid) && s.now != pid);
    let sign = if !new {
        false
    } else if *OLD {
        // SAFETY: takes a button's number.
        [1, 2, 4].map(|k| unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(k) }) != [0; 3]
            && desk::front() == Some(crate::clicks::under_the_pointer().1)
    } else {
        ears::unheard()
    };
    if !sign {
        return false;
    }
    *awaited = Some((pid, now + quirks::HEARD));
    drop(std::thread::spawn(move || {
        ears::until(pid, quirks::HEARD, || !ears::unheard());
        clock::trace(&format!("AWAITED ended after {:?}, unheard {}, called {:?} ago", clock::now().since(now), ears::unheard(), ears::since_called()));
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
        Some(app) => app != theirs && Some(u64::from(app)) == before && left(app) == Left::Without,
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
            state(|s| s.lent.opened(window));
            shown = Some(clock::now());
        }
        std::thread::park_timeout(quirks::UNANNOUNCED);
    }
}

/// How they left what they had open, for the app that is in front after it. If they chose that one, it is theirs.
fn left(app: u32) -> Left {
    let lent = state(|s| s.lent);
    if let Some(left) = lent.left(app) {
        return left;
    }
    let last = *lock(&LAST);
    let Some(seen) = lent.seen.filter(|_| lent.pid == app) else {
        return if last.clicked == app { theirs() } else { Left::Without };
    };
    let part = on_the_taskbar(last).then(|| uia::id_at(last.spot)).flatten();
    let left = how(last.clicked == app, desk::is_list(seen), last.escaped, part.as_deref());
    state(|s| s.lent.left = Some(left));
    if left == Left::With { theirs() } else { left }
}

/// Reads the front as if for the first time: whoever is there is the person's.
fn theirs() -> Left {
    missed();
    Left::With
}

/// The lent app is in front after a list of windows or another of Windows' own surfaces. Did they choose it? The last is
/// what Windows calls the part of the taskbar they clicked, if that was the last thing they did and it is known.
fn how(clicked_the_app: bool, list: bool, escaped: bool, part: Option<&str>) -> Left {
    match part {
        _ if clicked_the_app || list && !escaped => Left::With,
        _ if escaped => Left::Without,
        // An app's button brings that app and no other: one that hangs or is only starting leaves the taskbar in front.
        Some(id) if id.starts_with("Appid: ") => Left::With,
        Some(_) => Left::Without,
        None => Left::Unclear,
    }
}

#[cfg(test)]
#[path = "../tests/unit/choice.rs"]
mod tests;
