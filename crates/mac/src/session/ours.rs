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
    /// Who sent the last key or menu's command, where, and how many windows, and tabs in that one, there were as it went.
    had: Option<(Agent, El, usize, usize)>,
}

impl Session {
    /// The window that this is in.
    pub(crate) fn window_of(&self, c: &Control, until: Moment) -> Option<u64> {
        number(self.kept.el(c.id)?.get("AXWindow", until).ok()?.element()?, until).ok()
    }

    /// Something in this window was used by the step that began then.
    pub(crate) fn used(&mut self, window: Option<u64>, began: Moment) {
        self.ours.had = None;
        self.ours.claims.used(self.ours.who, window, began);
    }

    /// A step of this agent's begins.
    pub(crate) fn comes(&mut self, who: Agent, at: Moment) {
        self.ours.who = who;
        self.ours.claims.comes(who, at, || windows::numbers(self.pid));
    }

    /// A step of this agent's is about to open something in this app, or has just started it.
    pub(crate) fn opens(&mut self, who: Agent, at: Moment, runs: bool) {
        let open = if runs { windows::numbers(self.pid) } else { BTreeSet::new() };
        self.ours.claims.opens(who, at, &open);
    }

    fn windows(&self, until: Moment) -> Vec<El> {
        self.app.get("AXWindows", until).map(|w| w.elements()).unwrap_or_default()
    }

    /// How many windows there are, and how many tabs in this one.
    fn count(&self, window: &El, until: Moment) -> (usize, usize) {
        let inside = |el: &El| el.get("AXChildren", until).map(|c| c.elements()).unwrap_or_default();
        let is_tabs = |el: &El| el.get("AXRole", until).is_ok_and(|r| r.text() == "AXTabGroup");
        // A browser has them a few levels down.
        let mut level = inside(window);
        for _ in 0..4 {
            if let Some(tabs) = level.iter().find(|el| is_tabs(el)) {
                return (self.windows(until).len(), inside(tabs).len());
            }
            level = level.iter().take(MOST).flat_map(inside).collect();
        }
        (self.windows(until).len(), 0)
    }

    /// Whether a key of ours may go to the window that `which` names: `AXFocusedWindow` for keys, and `AXMainWindow` for a menu's
    /// command. Asked last before it is sent. `closes`: it is the one that closes a window or a tab.
    pub(crate) fn may_send(&mut self, which: &'static str, closes: bool, until: Moment) -> Result<(), No> {
        let who = self.ours.who;
        if let Some((whose, window, windows, tabs)) = self.ours.had.take() {
            let now = self.count(&window, until);
            if now.0 < windows || now.1 < tabs {
                self.ours.claims.closed(whose);
            }
        }
        let cursor = if self.ours.claims.wants_cursor(who) { self.cursor(until) } else { Cursor::Unknown };
        let in_use = |s: &Session| s.app.get(which, until)?.element().ok_or(Lost::Nothing);
        let had = in_use(self).ok().map(|w| (self.count(&w, until), w));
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
            Err(Lost::Nothing) if which == "AXMainWindow" && self.windows(until).is_empty() => {
                InUse::NoneOpen
            }
            Err(_) => InUse::Unknown,
        };
        let asks = Asks { window, cursor, closes };
        let may = self.ours.claims.may(who, asks);
        clock::trace(&format!("may it go there: {may:?}, {asks:?}"));
        may.map_err(No::Cannot)?;
        self.ours.had = had.map(|((windows, tabs), w)| (who, w, windows, tabs));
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

/// So many things of one level are looked through for the tabs.
const MOST: usize = 40;
