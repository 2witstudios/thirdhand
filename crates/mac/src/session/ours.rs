//! What the rule for keys has to know: which window of the app is in use, what was used in it, and what a key of ours closed. The rule
//! itself is the same on both systems.

use std::collections::BTreeSet;

use engine::claims::{Agent, Asks, Claims, Cursor, InUse};
use engine::hands::Moment;
use engine::view::Control;

use super::Session;
use crate::act::No;
use crate::asking::FIELDS;
use crate::ax::{El, Lost};
use crate::{clock, theirs, windows};

/// What agents did in the app, by the window server's numbers.
#[derive(Default)]
pub(crate) struct Ours {
    claims: Claims,
    /// Whose step it is.
    who: Agent,
    /// The windows there were as the last step began.
    open: BTreeSet<u64>,
    /// Whether the last step was a key or a menu's command.
    sent: bool,
    /// Which window was in use at the last read, how many tabs that had, and how many windows there were.
    saw: Option<(El, usize, usize)>,
}

impl Session {
    /// The window that this is in.
    pub(crate) fn window_of(&self, c: &Control, until: Moment) -> Option<u64> {
        number(self.kept.el(c.id)?.get("AXWindow", until).ok()?.element()?, until).ok()
    }

    /// Something in this window was used by the step that began then.
    pub(crate) fn used(&mut self, window: Option<u64>, began: Moment) {
        self.ours.claims.used(self.ours.who, window, began);
    }

    /// A step of this agent's begins. If the window server doesn't say what is open, the agent hasn't come yet, and no key of its goes.
    pub(crate) fn comes(&mut self, who: Agent, at: Moment) {
        (self.ours.who, self.ours.sent) = (who, false);
        if let Some(open) = self.open() {
            self.ours.claims.comes(who, at, || open);
        }
    }

    /// A step of this agent's is about to open something in this app, or has just started it.
    pub(crate) fn opens(&mut self, who: Agent, at: Moment, runs: bool) {
        if let Some(open) = if runs { self.open() } else { Some(BTreeSet::new()) } {
            self.ours.claims.opens(who, at, &open);
        }
    }

    /// Which windows there are. What was done in one that is no more is forgotten, before another gets its number.
    fn open(&mut self) -> Option<BTreeSet<u64>> {
        let open = windows::numbers(self.pid, false)?;
        self.ours.open.difference(&open).for_each(|w| self.ours.claims.gone(*w));
        self.ours.open.clone_from(&open);
        Some(open)
    }

    /// Whether it is sure that the app has no window, also none on another desktop.
    fn has_none(&self, until: Moment) -> bool {
        let none = self.app.get("AXWindows", until).is_ok_and(|w| w.elements().is_empty());
        let others = none.then(|| windows::numbers(self.pid, true));
        clock::trace(&format!("no window in use, none known: {none}, the window server has {others:?}"));
        others.flatten().is_some_and(|w| w.is_empty())
    }

    /// What a read shows. With a tab less in the same window another one is up, which can be the person's, whatever closed it. A window
    /// less counts if a key or a command did that: a dialog is answered by a click.
    pub(super) fn saw(&mut self, window: Option<El>, tabs: usize, windows: usize) {
        let now = window.map(|w| (w, tabs, windows));
        if let (Some(was), Some(now)) = (&self.ours.saw, &now)
            && (was.0 == now.0 && now.1 < was.1 || self.ours.sent && now.2 < was.2)
        {
            self.ours.claims.closed(self.ours.who);
        }
        self.ours.saw = now;
    }

    /// Whether a key of ours may go to the window that `which` names: `AXFocusedWindow` for keys, and `AXMainWindow` for a menu's
    /// command. Asked last before it is sent. `closes`: it is the one that closes a window or a tab.
    pub(crate) fn may_send(&mut self, which: &'static str, closes: bool, until: Moment) -> Result<(), No> {
        let who = self.ours.who;
        let in_use = |s: &Session| s.app.get(which, until)?.element().ok_or(Lost::Nothing);
        let first = in_use(self).and_then(|w| number(w, until)).ok();
        let cursor = first.filter(|w| self.ours.claims.wants_cursor(who, *w)).map(|_| self.cursor(until));
        // From here on it has to be quick, since they can go to another window at any moment.
        let at = in_use(self);
        for (window, when) in theirs::uses(self.ears.key(), at.as_ref().ok()) {
            match window.map(|w| number(w, until)) {
                Some(Err(Lost::Gone)) => {}
                window => self.ours.claims.person(window.and_then(Result::ok), when),
            }
        }
        let window = match at.and_then(|w| number(w, until)) {
            Ok(window) => InUse::Window(window),
            Err(Lost::Nothing) if which == "AXMainWindow" && self.has_none(until) => InUse::NoneOpen,
            Err(_) => InUse::Unknown,
        };
        // It is in the window that was in use as it was asked for.
        let cursor = cursor.filter(|_| first.map(InUse::Window) == Some(window)).unwrap_or(Cursor::Unknown);
        let asks = Asks { window, cursor, closes };
        let may = self.ours.claims.may(who, asks);
        clock::trace(&format!("may it go there: {may:?}, {asks:?}"));
        may.map_err(No::Cannot)?;
        self.ours.sent = true;
        Ok(())
    }

    fn cursor(&self, until: Moment) -> Cursor {
        let el = match self.app.get("AXFocusedUIElement", until).map(|f| f.element()) {
            Err(Lost::Nothing) => return Cursor::Free,
            Ok(Some(el)) => el,
            _ => return Cursor::Unknown,
        };
        let Ok(role) = el.get("AXRole", until).map(|r| r.text()) else { return Cursor::Unknown };
        match el.get("AXValue", until) {
            Ok(value) if FIELDS.contains(&role.as_str()) => {
                if value.text().is_empty() {
                    Cursor::Free
                } else {
                    Cursor::InText
                }
            }
            _ if FIELDS.contains(&role.as_str()) => Cursor::Unknown,
            _ if matches!(role.as_str(), "AXWebArea" | "AXGroup" | "AXUnknown") => Cursor::Unknown,
            _ => Cursor::Free,
        }
    }
}

/// The window server's number of this window, or of the one that it is a sheet of.
fn number(mut window: El, until: Moment) -> Result<u64, Lost> {
    while window.get("AXRole", until)?.text() == "AXSheet" {
        window = window.get("AXParent", until)?.element().ok_or(Lost::Unclear)?;
    }
    window.window().and_then(|n| u64::try_from(n).ok()).ok_or(Lost::Unclear)
}
