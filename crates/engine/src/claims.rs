//! In which window of an app a key of an agent's may go, or a menu's command. The person can have windows in the same app, with
//! their draft in one, and both go to whichever is in use there. So each agent has a [`Claim`] in each run of an app. A platform tells it
//! what it finds out. What it can't find out it says too, and that always counts for the person.

mod bar;

use std::collections::BTreeSet;
use std::time::Duration;

pub use bar::{BAR, NOTHING_NAMED, Own};

use crate::hands::Moment;

/// They did something there after the agent did.
pub const THEIRS: &str =
    "The person was in that window last. Click or type into a control there first, then press the key.";
/// Any other window that isn't known to be the agent's.
pub const ELSEWHERE: &str = "No key was sent: the app's cursor isn't known to be in the window you work in, and the person may be typing there. Click the field or a control in your window first, then press the key.";
/// The app doesn't say which window is in use, or it isn't known which ones it has.
pub const UNTOLD: &str = "No key was sent: it can't be told which of the app's windows would get it, and the person may be typing in one. Look at the app again, and click a control there first.";
/// The agent used nothing in this window yet, and there can be a text in it: the person's, or a name that a dialog has filled in.
pub const DRAFT: &str = "No key was sent: the cursor may be in a field that has text in it already, and you used nothing in this window yet. Click or type into the field or a control there first, then press the key.";

/// It could go first in a window where the agent has used nothing, but this one isn't as the agent was shown it, or it can't be told.
pub const FIRST: &str = "Click something in the window first.";

/// What the person did so shortly before a step counts as done after it.
pub const BEFORE: Duration = Duration::from_secs(2);

/// The window that a key would go to. One that keeps another from being used, such as a sheet, is given as that other one. Any other has
/// its own number, also if some hidden window owns them all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InUse {
    /// This one.
    Window(u64),
    /// The app is known to have none open, so there is no text of the person's to hit. Only a menu's command goes there. One that is
    /// minimised, hidden or on another desktop is open, and an app that doesn't answer is [`Unknown`](Self::Unknown).
    NoneOpen,
    /// The app doesn't say.
    Unknown,
}

/// Where the cursor is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cursor {
    /// In no text, or in an empty one.
    Free,
    /// In a text that isn't empty.
    InText,
    /// The app doesn't say.
    Unknown,
}

/// What one agent did in one run of an app.
///
/// Wherever it takes the windows that are open, that is ALL of the app's, also minimised and hidden ones and those on another desktop. One
/// that is missing once counts as new from then on, and a key can go into the person's. If they can't be told, or only in part, say none
/// of it, and let no key go in that step.
#[derive(Clone, Debug)]
pub struct Claim {
    /// When it came to the app.
    came: Moment,
    /// The windows that were there before it, or before a step of its opened something.
    old: BTreeSet<u64>,
    /// It started the app, or opened something in it.
    opened: bool,
    /// Where it used something, and when that step began. The last one at the end.
    used: Vec<(u64, Moment)>,
    /// It closed something since it used anything: what is up now can be the person's.
    shut: bool,
    /// What it did for the cursor, in a browser.
    bar: bar::Bar,
}

impl Claim {
    /// The agent's first step in the app begins, which has these windows open: none if that step starts it.
    pub fn new(at: Moment, open: BTreeSet<u64>) -> Claim {
        let bar = bar::Bar::of(&open);
        Claim { came: at, old: open, opened: false, used: Vec::new(), shut: false, bar }
    }

    /// A step of the agent's is about to open something in the app, or starts it.
    pub fn opens(&mut self, open: BTreeSet<u64>) {
        self.bar.opens(&open);
        (self.old, self.opened) = (open, true);
    }

    /// A step that began then did something to a control in this window. No look does, no key, and nothing that was refused. If it isn't
    /// known in which one, nothing is the agent's any more. For a click that closed a tab or a window say [`closed`](Self::closed).
    /// `field`: the one of the browser's own that this was, if it was one.
    pub fn used(&mut self, window: Option<u64>, field: Option<Own>, began: Moment) {
        let Some(window) = window else { return self.closed() };
        self.used.retain(|(w, _)| *w != window);
        self.used.push((window, began));
        self.shut = false;
        self.bar.used(window, field);
    }

    /// A key, a command or a click of the agent's closed a window or a tab, and what was under it can be the person's. For a key or a
    /// command say so before it goes, whatever becomes of it: ended for nothing costs a click, and left open it can cost a text.
    pub fn closed(&mut self) {
        self.used.clear();
        (self.opened, self.shut) = (false, true);
        self.bar.closed();
    }

    /// A key or a command of the agent's goes to this window, with the cursor in this field of the browser's own, or in none. Say so last
    /// before it goes, and if it closes something then before [`closed`](Self::closed). `commands`: it is one that can bring the cursor
    /// elsewhere, as that for the address bar does. No letter does, nor Return, Tab, Escape or an arrow.
    pub fn sends(&mut self, window: u64, cursor: Option<Own>, commands: bool) {
        self.bar.sends(window, cursor, commands);
    }

    /// Another agent does something in the app, so where the cursor is afterwards is no doing of this one.
    pub fn another(&mut self) {
        self.bar.another();
    }

    /// Whether a key may go into this field of the browser's own, or a command that acts on the cursor. Ask it together with
    /// [`may`](Self::may), which knows whether the person used the window since.
    pub fn may_in(&self, field: Own) -> Result<(), &'static str> {
        self.bar.may(field)
    }

    /// Whether the agent's last doing in this window can have put the cursor into a field of the browser's own. Only then is it worth the
    /// front to find out, if nothing is named from behind.
    pub fn may_have_put(&self, window: u64) -> bool {
        self.bar.may_have_put(window)
    }

    /// This window isn't shown any more, though the app may keep it and show it again. Then it is as one that just came: whoever opened it
    /// is the one who works in it.
    pub fn shut(&mut self, window: u64) {
        self.used.retain(|(w, _)| *w != window);
    }

    /// These windows are open now. Say so before the number of one that is gone can be given to another. From then on what the person did
    /// in one that is gone has to count for `may` as done in the app, but in no window that is there.
    pub fn now(&mut self, open: &BTreeSet<u64>) {
        self.old.retain(|w| open.contains(w));
        self.used.retain(|(w, _)| open.contains(w));
        self.bar.now(open);
    }

    /// Whether this window was there before the agent did anything in the app, so that the person can have left the cursor in it.
    pub fn was_there(&self, window: u64) -> bool {
        self.old.contains(&window)
    }

    fn mine(&self, window: u64) -> Option<Moment> {
        self.used.iter().find(|(w, _)| *w == window).map(|(_, at)| *at)
    }

    /// Whether [`may`](Self::may) needs to know where the cursor is, for a key to this window.
    pub fn wants_cursor(&self, window: u64) -> bool {
        self.mine(window).is_none()
    }

    /// Whether a key may go there, or a menu's command, or what the agent hears. Ask last before it goes: they can go to another window
    /// at any moment. `person`: whether they pressed a key or a button after that moment, in this window or where that isn't known, or
    /// for `None` in any window of the app.
    pub fn may(
        &self,
        window: InUse,
        cursor: Cursor,
        person: impl Fn(Option<u64>, Moment) -> bool,
    ) -> Result<(), &'static str> {
        let window = match window {
            InUse::NoneOpen => return Ok(()),
            InUse::Unknown => return Err(UNTOLD),
            InUse::Window(window) => window,
        };
        let before = |at: Moment| Moment(at.0.saturating_sub(BEFORE));
        let mine = self.mine(window);
        // What they did in one before the agent came is no matter: that one is old.
        if person(Some(window), before(mine.unwrap_or(self.came))) {
            return Err(THEIRS);
        }
        let known = mine.is_some() || !self.old.contains(&window);
        let last = self.used.last().is_some_and(|(w, _)| *w == window);
        let alone = last || !person(None, before(self.came));
        if !known || !alone || self.used.is_empty() && !self.opened {
            return Err(ELSEWHERE);
        }
        // Also in one that came since: they can have opened it from another app.
        if mine.is_none() && cursor != Cursor::Free { Err(DRAFT) } else { Ok(()) }
    }

    /// Whether what may be a first step goes where [`may`](Self::may) refuses. `shown`: when the agent last saw this very window in an answer,
    /// if it still has the same title and the same tab. Ask it last too. It is no use of the window, and once
    /// the agent has used something there it is no first step any more.
    pub fn may_first(
        &self,
        window: InUse,
        shown: Option<Moment>,
        person: impl Fn(Option<u64>, Moment) -> bool,
    ) -> bool {
        let since = shown.map(|at| Moment(at.0.saturating_sub(BEFORE)));
        matches!(window, InUse::Window(w) if !self.shut && self.mine(w).is_none() && since.is_some_and(|at| !person(Some(w), at)))
    }
}
