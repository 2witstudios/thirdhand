//! What the rule for keys has to know: which window of the app is in use, what was used in it, and what a key of ours closed. The rule
//! itself is the same on both systems.

use std::collections::BTreeSet;

use engine::claims::{Claim, Cursor, FIRST, InUse, NOTHING_NAMED, Own, UNTOLD};
use engine::hands::Moment;
use engine::view::{Control, Id, Role};

use super::Session;
use crate::act::No;
use crate::asking::FIELDS;
use crate::ax::{El, Lost};
use crate::{clock, theirs, windows};

/// The most agents that are told apart in one app. Whoever nobody can tell is a new one with each step. One that is forgotten comes anew,
/// and then every window counts as there before it.
const MOST: usize = 16;

/// What agents did in the app, by the window server's numbers.
#[derive(Default)]
pub(crate) struct Ours {
    /// Whoever came last is last.
    claims: Vec<(u64, Claim)>,
    /// Whose step it is, by what the permit says.
    who: u64,
    /// Whether it is known which windows the app had as that began.
    listed: bool,
    /// Whether the last step was a key or a menu's command.
    sent: bool,
    /// Those that agents used something in, with their numbers.
    used: Vec<(El, u64)>,
    /// What each window showed as it was read last, the latest at the end.
    saw: Vec<Saw>,
    /// The tab that an agent chose, and whether a read has shown it up since. Until another one is up.
    chose: Option<(Id, bool)>,
}

/// What is about to go.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sends {
    /// The window that gets it: `AXFocusedWindow` for keys, and `AXMainWindow` for a menu's command.
    pub(crate) to: &'static str,
    /// It closes a window or a tab.
    pub(crate) closes: bool,
    /// It does something to what has the cursor, as every key does.
    pub(crate) acts: bool,
    /// It can bring the cursor elsewhere: one with a command key, or a menu's command.
    pub(crate) commands: bool,
    /// When the read began that the agent was shown last, if this may go to a window in which it used nothing yet.
    pub(crate) first: Option<Moment>,
    /// It goes to the window and not to its cursor.
    pub(crate) beside: bool,
}

/// Which window was in use, how many tabs it had and which one was up, and how many windows there were.
struct Saw {
    window: El,
    tabs: usize,
    up: Option<Id>,
    windows: usize,
}

impl Ours {
    pub(super) fn who(&self) -> u64 {
        self.who
    }

    /// This agent's, which is the last from here on.
    fn of(&mut self, who: u64, new: impl FnOnce() -> Claim) -> &mut Claim {
        let had = self.claims.iter().position(|(a, _)| *a == who).map(|n| self.claims.remove(n));
        if self.claims.len() >= MOST {
            self.claims.remove(0);
        }
        self.claims.push(had.unwrap_or_else(|| (who, new())));
        let last = self.claims.len() - 1;
        &mut self.claims[last].1
    }

    /// Whether a tab or a window is gone by this read, so that what is up now can be the person's. With a tab less in the same window it is, whatever
    /// closed that. So it is with another tab up than before, unless the agent chose that: the list can be late. A window less counts if a key or a
    /// command did that: a dialog is answered by a click. While a page `asks` something its question is in use, or the browser names no tabs, and
    /// the page can close its tab by the answer. So what was seen before that is kept, for when the browser names them again.
    fn shows_less(&mut self, now: Saw, asks: bool) -> bool {
        let mut less = self.sent && self.saw.last().is_some_and(|last| now.windows < last.windows);
        if self.saw.len() > MOST {
            self.saw.remove(0);
        }
        let was = self.saw.iter().position(|was| was.window == now.window).map(|n| self.saw.remove(n));
        let Some(was) = was else {
            self.saw.push(now);
            return less;
        };
        if asks && now.tabs == 0 && was.tabs > 0 {
            self.saw.push(Saw { windows: now.windows, ..was });
            return less;
        }
        let chosen;
        (chosen, self.chose) = choice(self.chose, was.up, now.up);
        less |= now.tabs < was.tabs || now.tabs == was.tabs && now.up != was.up && !chosen;
        self.saw.push(now);
        less
    }

    fn all(&mut self) -> impl Iterator<Item = &mut Claim> {
        self.claims.iter_mut().map(|(_, claim)| claim)
    }
}

impl Session {
    /// The window that this is in.
    pub(crate) fn window_of(&self, c: &Control, until: Moment) -> Option<(El, u64)> {
        numbered(self.kept.el(c.id)?.get("AXWindow", until).ok()?.element()?, until).ok()
    }

    /// Something in this window was used by the step that began then: this field of the browser's own, if it was one.
    pub(crate) fn used(&mut self, window: Option<(El, u64)>, field: Option<Own>, began: Moment) {
        let who = self.ours.who;
        for (a, claim) in &mut self.ours.claims {
            if *a == who {
                claim.used(window.as_ref().map(|(_, n)| *n), field, began);
            } else {
                claim.another();
            }
        }
        self.ours.used.extend(window.filter(|w| !self.ours.used.contains(w)));
    }

    /// Before a control is used: whether that can close a tab, since it is in the tab's own item, as its Close is. The app can go on listing
    /// that tab for a moment. A tab that is chosen is no other's doing.
    pub(crate) fn may_shut_a_tab(&mut self, c: &Control, until: Moment) -> bool {
        if c.place.is_page() {
            return false;
        }
        if c.role == Role::Tab {
            self.ours.chose = Some((c.id, false));
            // Another agent didn't choose it, and it can be the person's.
            let who = self.ours.who;
            self.ours.claims.iter_mut().filter(|(a, _)| *a != who).for_each(|(_, c)| c.closed());
            return false;
        }
        let mut el = self.kept.el(c.id);
        for _ in 0..2 {
            el = match el.map(|el| el.get("AXParent", until)) {
                Some(Ok(parent)) => parent.element(),
                None | Some(Err(Lost::Nothing)) => return false,
                Some(Err(_)) => return true,
            };
            match el.as_ref().map(|el| el.get("AXSubrole", until)) {
                Some(Ok(sort)) if sort.text() != "AXTabButton" => {}
                None | Some(Err(Lost::Nothing)) => {}
                _ => return true,
            }
        }
        false
    }

    /// What was under a tab or a window that closed can be the person's, whichever agent goes there next.
    pub(crate) fn closed(&mut self) {
        self.ours.all().for_each(Claim::closed);
    }

    /// A step of this agent's begins. If the window server doesn't say what is open, no key goes in it: one of theirs could have come.
    pub(crate) fn comes(&mut self, who: u64, at: Moment) {
        (self.ours.who, self.ours.sent) = (who, false);
        let open = windows::numbers(self.pid, false);
        self.ours.listed = open.is_some();
        if let Some(open) = open {
            self.ours.all().for_each(|c| c.now(&open));
            self.ours.of(who, || Claim::new(at, open));
        }
    }

    /// The step of this agent's that begins opens something in this app, or has just started it.
    pub(crate) fn opens(&mut self, who: u64, at: Moment, runs: bool) {
        let open = if runs { windows::numbers(self.pid, false) } else { Some(BTreeSet::new()) };
        if let Some(open) = open {
            self.ours.of(who, || Claim::new(at, BTreeSet::new())).opens(open);
        }
    }

    /// Whether it is sure that the app has no window, also none on another desktop.
    fn has_none(&self, until: Moment) -> bool {
        let none = self.app.get("AXWindows", until).is_ok_and(|w| w.elements().is_empty());
        let others = none.then(|| windows::numbers(self.pid, true));
        clock::trace(&format!("no window in use, none known: {none}, the window server has {others:?}"));
        others.flatten().is_some_and(|w| w.is_empty())
    }

    /// What a read shows. The app can keep a window that is gone and show it again, for the person, so nothing that was used in it counts any more.
    pub(super) fn saw(&mut self, window: Option<El>, controls: &[Control], windows: &[El]) {
        let shut: Vec<_> = self.ours.used.extract_if(.., |(w, _)| !windows.contains(w)).collect();
        for (_, shut) in shut {
            self.ours.all().for_each(|c| c.shut(shut));
        }
        let tabs = || controls.iter().filter(|c| c.role == Role::Tab && !c.place.is_page());
        let up = tabs().find(|c| c.selected).map(|c| c.id);
        let Some(window) = window else { return };
        let now = Saw { window, tabs: tabs().count(), up, windows: windows.len() };
        let asks = controls.iter().any(|c| c.role == Role::Dialog);
        let (tabs, open) = (now.tabs, now.windows);
        if self.ours.shows_less(now, asks) {
            clock::trace(&format!(
                "a tab or a window is gone: {tabs} tabs now, {open} windows, a dialog {asks}"
            ));
            self.closed();
        }
    }

    /// Whether a key of ours may go, or a menu's command. Asked last before it is sent.
    pub(crate) fn may_send(&mut self, sends: Sends, until: Moment) -> Result<(), No> {
        let (window, own) = self.judged(sends, false, until)?;
        self.goes(window, own, sends);
        Ok(())
    }

    /// Before the front is asked for it: the same as far as it can be told from behind, so that nothing is lent for what is refused then.
    pub(crate) fn may_ask(&mut self, sends: Sends, until: Moment) -> Result<(), No> {
        self.judged(sends, true, until).map(drop)
    }

    fn judged(&mut self, sends: Sends, behind: bool, until: Moment) -> Result<(InUse, Option<Own>), No> {
        let in_use = |s: &Session| s.app.get(sends.to, until)?.element().ok_or(Lost::Nothing);
        let first = in_use(self).and_then(|w| Ok((number(w.clone(), until)?, w))).ok();
        let own = first.as_ref().map(|(n, _)| self.own_cursor(*n, sends, behind, until));
        let claim = self.ours.claims.iter().find(|(a, _)| *a == self.ours.who).filter(|_| self.ours.listed);
        let Some((_, claim)) = claim else { return Err(No::Cannot(UNTOLD)) };
        let own = match own {
            // Chrome names its address bar only in front.
            Some(Err(No::Cannot(NOTHING_NAMED)))
                if behind && first.as_ref().is_some_and(|(n, _)| claim.may_have_put(*n)) =>
            {
                Ok(None)
            }
            own => own.transpose().map(Option::flatten),
        };
        let shown = |at: &Moment| first.as_ref().is_some_and(|(_, w)| self.is_as_shown(*at, w, until));
        let as_shown = sends.first.filter(shown);
        let cursor = first
            .as_ref()
            .filter(|(n, _)| !behind && claim.wants_cursor(*n))
            .map(|(_, w)| self.cursor(w, until));
        // From here on it has to be quick, since they can go to another window at any moment.
        let at = in_use(self);
        let theirs = self.they_used(at.as_ref().ok(), until);
        let window = match at.and_then(|w| number(w, until)) {
            Ok(window) => InUse::Window(window),
            Err(Lost::Nothing) if sends.to == "AXMainWindow" && self.has_none(until) => InUse::NoneOpen,
            Err(_) => InUse::Unknown,
        };
        // In front it can be told, and an app can name another thing there than from behind.
        if behind && !matches!(window, InUse::Window(_)) {
            return Ok((window, None));
        }
        let cursor = if behind { Some(Cursor::Free) } else { cursor };
        // It is in the window that was in use as it was asked for.
        let cursor = cursor
            .filter(|_| first.map(|(n, _)| InUse::Window(n)) == Some(window))
            .unwrap_or(Cursor::Unknown);
        let person = |w: Option<u64>, since| {
            theirs.iter().any(|(used, at)| *at > since && (w.is_none() || used.is_none() || *used == w))
        };
        let mut may = claim.may(window, cursor, person);
        if may.is_err() && sends.first.is_some() {
            may = claim.may_first(window, as_shown, person).then_some(()).ok_or(FIRST);
        }
        clock::trace(&format!("may it go there: {may:?}, {window:?}, {cursor:?}, they used {theirs:?}"));
        may.map_err(No::Cannot)?;
        let (own, el) = own?.unzip();
        if let Some(own) = own.filter(|_| sends.acts) {
            let put = claim.may_in(own);
            clock::trace(&format!(
                "the cursor is in the browser's own {own:?}, put there by the agent: {}",
                put.is_ok()
            ));
            put.map_err(No::Cannot)?;
        }
        // It moved while all of this was asked.
        if let Some(el) = el.filter(|_| !behind)
            && self.app.get("AXFocusedUIElement", until)?.element() != Some(el)
        {
            return Err(No::Changed);
        }
        Ok((window, own))
    }

    /// In which windows they did something, and when, with this one in use now. One that nobody can tell counts for each.
    pub(super) fn they_used(&self, now: Option<&El>, until: Moment) -> Vec<(Option<u64>, Moment)> {
        let number = |(w, at): (Option<El>, _)| match w.map(|w| number(w, until)) {
            // That window is no more, but they were in the app.
            Some(Err(Lost::Gone)) => (Some(0), at),
            window => (window.and_then(Result::ok), at),
        };
        theirs::uses(self.ears.key(), now).into_iter().map(number).collect()
    }

    /// Whether they can have left the cursor in this window.
    pub(super) fn is_theirs(&self, window: u64, until: Moment) -> bool {
        let theirs = self.they_used(None, until);
        let person = |w: u64| theirs.iter().any(|(used, _)| used.is_none_or(|used| used == w));
        let claim = self.ours.claims.iter().find(|(a, _)| *a == self.ours.who);
        claim.is_none_or(|(_, claim)| claim.was_there(window)) || person(window)
    }

    /// It goes there now, with the cursor in this field of the browser's own, or in none.
    fn goes(&mut self, window: InUse, cursor: Option<Own>, sends: Sends) {
        let who = self.ours.who;
        for (a, claim) in &mut self.ours.claims {
            match window {
                InUse::Window(window) if *a == who => claim.sends(window, cursor, sends.commands),
                _ if *a == who => {}
                _ => claim.another(),
            }
        }
        if sends.closes {
            self.closed();
        }
        self.ours.sent = true;
    }

    /// Where the cursor is, with this window in use. An app that draws its text itself can name nothing, or only the window. In a dialog
    /// that means that no field has it.
    fn cursor(&self, window: &El, until: Moment) -> Cursor {
        let el = match self.app.get("AXFocusedUIElement", until).map(|f| f.element()) {
            Err(Lost::Nothing) => None,
            Ok(Some(el)) => Some(el),
            _ => return Cursor::Unknown,
        };
        let says = |el: &El, name| el.get(name, until).map(|v| v.text()).unwrap_or_default();
        let role = el.as_ref().map_or_else(|| "AXWindow".to_owned(), |el| says(el, "AXRole"));
        let free = match role.as_str() {
            role if FIELDS.contains(&role) => {
                let value = el.and_then(|el| el.get("AXValue", until).ok()).map(|v| v.text());
                return value
                    .map_or(Cursor::Unknown, |v| if v.is_empty() { Cursor::Free } else { Cursor::InText });
            }
            "AXWindow" | "AXSheet" => {
                let (role, sort) = (says(window, "AXRole"), says(window, "AXSubrole"));
                let modal = window.get("AXModal", until).is_ok_and(|v| v.flag() == Some(true));
                clock::trace(&format!("nothing in it has the cursor: {role}, {sort}, modal {modal}"));
                modal || role == "AXSheet" || ["AXDialog", "AXSystemDialog"].contains(&&*sort)
            }
            role => NO_TEXT.contains(&role),
        };
        if free { Cursor::Free } else { Cursor::Unknown }
    }
}

/// Whether the tab that is up now is the one that an agent chose, and what is left of that choice. It is over once another is up after it.
/// Until then the app can go on showing the one from before for a moment.
fn choice(chose: Option<(Id, bool)>, was: Option<Id>, up: Option<Id>) -> (bool, Option<(Id, bool)>) {
    match chose {
        Some((id, _)) if up == Some(id) => (true, Some((id, true))),
        Some((id, false)) if up == was => (false, Some((id, false))),
        _ => (false, None),
    }
}

/// What has the cursor and holds no text of its own.
const NO_TEXT: [&str; 13] = [
    "AXButton",
    "AXCheckBox",
    "AXRadioButton",
    "AXPopUpButton",
    "AXMenuButton",
    "AXDisclosureTriangle",
    "AXLink",
    "AXSlider",
    "AXIncrementor",
    "AXTable",
    "AXOutline",
    "AXList",
    "AXBrowser",
];

/// The window server's number of this window, or of the one that it is a sheet of.
pub(super) fn number(window: El, until: Moment) -> Result<u64, Lost> {
    numbered(window, until).map(|(_, n)| n)
}

/// The same, and which one that is.
fn numbered(mut window: El, until: Moment) -> Result<(El, u64), Lost> {
    while window.get("AXRole", until)?.text() == "AXSheet" {
        window = window.get("AXParent", until)?.element().ok_or(Lost::Unclear)?;
    }
    let number = window.window().and_then(|n| u64::try_from(n).ok()).ok_or(Lost::Unclear)?;
    Ok((window, number))
}

#[cfg(test)]
#[path = "../../tests/unit/ours.rs"]
mod tests;
