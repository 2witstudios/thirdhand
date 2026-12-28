//! What the person chose while an app was lent the front, with the taskbar, the start menu or a list of windows. It goes
//! by what was seen: which of these was in front, and how they left it. Never by how long ago that was.

use std::time::Duration;

use engine::hands::Moment;
use engine::record::TOUCHED;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::front::{afresh, ask_for, state, to_front};
use crate::{clicks, clock, desk, ears, order, quirks, uia};

/// The keys that say how somebody left it. Of any other the ears keep only that it was one.
pub(crate) const KEYS: [VIRTUAL_KEY; 5] = [VK_ESCAPE, VK_LWIN, VK_RWIN, VK_RETURN, VK_SPACE];

/// How they left it, for the app that is in front after that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Left {
    /// With this app, which is theirs from then on, also if it is the one that was lent the front.
    Chose,
    /// Without choosing: with Escape, or by closing the start menu the way they opened it.
    Without,
    /// Nobody can tell. The app is left where it is.
    Unclear,
}

/// Which of Windows' own surfaces were in front since the front was lent, or since an app was.
#[derive(Clone, Copy, Default)]
pub(crate) struct Seen {
    any: bool,
    menu: bool,
    /// They had chosen before their own app was there once more, as it is until a slow one comes.
    chosen: bool,
    /// The app came so long after they had called one that nobody can tell whether it is that one.
    late: bool,
}

impl Seen {
    /// An app came this long after they had called one. The record says "theirs" up to a second. So near to it nobody can
    /// tell, and it isn't to say that they called this one.
    pub(crate) fn by_time(called: Duration) -> (Duration, Option<Self>) {
        let late = near(called, TOUCHED).then(|| Self { late: true, ..Self::default() });
        (if late.is_some() { called.max(TOUCHED) } else { called }, late)
    }
}

fn near(since: Duration, limit: Duration) -> bool {
    since.abs_diff(limit) < quirks::HEARD
}

#[derive(Default)]
pub(crate) struct Choice {
    seen: Seen,
    /// When they chose something that hasn't come yet, and their own app is in front until it does.
    awaited: Option<Moment>,
    /// The last click on one of them, until one is in front.
    coming: Option<Moment>,
    /// Where they clicked last.
    spot: (i32, i32),
    /// What became of the last one, and for which app.
    made: Option<(u32, Left)>,
}

impl Choice {
    /// The front is lent, and what was before doesn't count.
    pub(crate) fn anew(&mut self) {
        *self = Choice { spot: self.spot, ..Choice::default() };
        let _ = desk::pressed();
    }

    /// One is in front.
    pub(crate) fn opened(&mut self, window: isize) {
        self.seen =
            Seen { any: true, menu: self.seen.menu || desk::class(window) == desk::MENU, ..Seen::default() };
        self.coming = None;
    }

    /// An app is. What was seen before it counts for this one only. The word that the taskbar was in front can come after
    /// the app itself, and then their click on it has to do. Their own app may be there before what that click brings.
    pub(crate) fn over(&mut self, pid: u32, own: bool) -> Option<Seen> {
        self.made = self.made.filter(|m| m.0 == pid);
        let clicked = !own && self.coming() && self.coming.take().is_some();
        let seen = std::mem::take(&mut self.seen);
        let since = self.awaited.take_if(|_| !own || seen.any).map(|at| clock::now().since(at));
        let late = since.is_some_and(|since| near(since, quirks::LATE));
        let chosen = since.is_some_and(|since| since < quirks::LATE);
        Some(Seen { any: seen.any || clicked || chosen || late, chosen, late, ..seen }).filter(|s| s.any)
    }

    /// Their own app is there after one of them. It came by itself, so what they chose is still to come.
    pub(crate) fn own(&mut self, pid: u32, how: Left) {
        self.awaited = (how == Left::Chose && !ears::clicked_last(pid)).then(clock::now);
    }

    /// Whether they have clicked on the taskbar, and it isn't in front yet. It may never be.
    fn coming(&self) -> bool {
        self.coming.is_some_and(|at| clock::now().since(at) < quirks::FRONT)
    }

    pub(crate) fn is(&mut self, pid: u32, how: Left) {
        self.made = Some((pid, how));
    }

    pub(crate) fn of(&self, pid: u32) -> Option<Left> {
        self.made.filter(|m| m.0 == pid).map(|m| m.1)
    }
}

/// The person has clicked on this window.
pub(crate) fn clicked(window: isize, spot: (i32, i32)) {
    let coming = desk::is_launcher(window).then(clock::now);
    state(|s| (s.choice.spot, s.choice.coming) = (spot, coming));
}

pub(crate) fn coming() -> bool {
    state(|s| s.choice.coming())
}

pub(crate) fn how(pid: u32, seen: Seen) -> Left {
    if ears::clicked_last(pid) {
        return Left::Chose;
    }
    if seen.late || seen.chosen {
        return if seen.late { Left::Unclear } else { Left::Chose };
    }
    match VIRTUAL_KEY(ears::last_key()) {
        VK_ESCAPE | VK_LWIN | VK_RWIN => Left::Without,
        // The last was a click. With the start menu open one on its button closes it, and one on an app's goes there.
        VIRTUAL_KEY(0) => {
            let spot = state(|s| s.choice.spot);
            if !seen.menu || !desk::is_taskbar(clicks::under(spot)) {
                return Left::Chose;
            }
            match uia::id_at(spot).as_deref() {
                Some("StartButton" | "SearchButton") => Left::Without,
                None | Some("") => Left::Unclear,
                Some(_) => Left::Chose,
            }
        }
        // In the start menu Return chooses, and Space may. No other key does.
        VK_SPACE if seen.menu => Left::Unclear,
        VK_RETURN => Left::Chose,
        _ if seen.menu => Left::Without,
        _ => Left::Chose,
    }
}

/// Asks for the person's window: at once, and if wanted sees that it came, or once they have chosen one.
pub(crate) fn put_back(window: isize, sees: bool) {
    // The start menu may be just coming up, and then nothing is in front.
    let opening = || desk::front().is_none() && ears::since_called() < quirks::FRONT;
    // To ask for the front in the moment of their click takes the click from the taskbar.
    let asked = std::time::Instant::now();
    let unheard = desk::pressed() && ears::since_called() > quirks::HEARD;
    if unheard || desk::choosing() || desk::in_a_launcher() || opening() || coming() {
        let (turn, calls) = state(|s| (s.turns, ears::calls()));
        drop(std::thread::spawn(move || {
            let end = clock::now() + quirks::HEARD;
            while unheard && ears::calls() == calls && !clock::left(end).is_zero() {
                std::thread::park_timeout(Duration::from_millis(1));
            }
            after(window, turn);
        }));
    } else if sees {
        to_front(window);
    } else {
        ask_for(window);
        println!("GAP {:?}", asked.elapsed());
    }
}

/// The person is just choosing a window with Alt+Tab, and what they choose goes before what they had. To ask for
/// the front while the list is up closes it, and they would be back where they were. The same goes for the start menu,
/// the taskbar and all else of Windows' own that they open: what they type is for that. If they leave it without
/// choosing, the front is given back.
fn after(window: isize, turn: u64) {
    let lent = state(|s| s.record.front().app);
    let mut shown = None;
    let ours = || state(|s| s.turns) == turn;
    // Between the list and what they chose, the app before can be there once more.
    while ours()
        && (desk::choosing()
            || desk::in_a_launcher()
            || desk::front().is_none()
            || coming()
            || shown.is_some_and(|at| clock::now().since(at) < quirks::CHOSEN))
    {
        if desk::listed() || desk::in_a_launcher() {
            shown = Some(clock::now());
            afresh();
        }
        std::thread::park_timeout(quirks::UNANNOUNCED);
    }
    let there = desk::front().map(desk::app_of).filter(|app| Some(u64::from(*app)) == lent);
    let Some(app) = there.filter(|_| ours()) else { return };
    // Notes how they left it.
    afresh();
    match state(|s| s.choice.of(app)) {
        Some(Left::Chose | Left::Unclear) => {}
        None if ears::clicked_last(app) => keep(app),
        Some(Left::Without) | None => ask_for(window),
    }
}

/// The app the front was lent to is the person's now. They chose it.
pub(crate) fn keep(pid: u32) {
    let window = state(|s| {
        s.record.kept(pid.into());
        let window = desk::front().filter(|w| desk::app_of(*w) == pid)?;
        if s.record.front().theirs != Some(pid.into()) {
            return None;
        }
        s.touched.remove(&pid);
        s.last = window;
        Some(window)
    });
    if let Some(window) = window {
        order::raise(window);
    }
}
