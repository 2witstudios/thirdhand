//! In which window of an app a key of ours may be pressed, or a menu command given. The person can have windows in the same app, and
//! both go to whichever is in use there. The rule is the same on both systems.

use std::collections::HashSet;
use std::time::Duration;

use engine::hands::Moment;
use engine::view::Control;

use super::Session;
use crate::act::No;
use crate::asking::FIELDS;
use crate::ax::{El, Lost};
use crate::{clock, theirs, windows};

const THEIRS: &str =
    "The person was in that window last. Click or type into a control there first, then press the key.";
const ANOTHER: &str = "This isn't the window you used last, and the person has been in this app since. Click or type into a control there first, then press the key.";
const NOTHING: &str = "Nothing in this app was used yet. Click or type into a control in the window you mean first, then press the key.";
const DRAFT: &str = "The cursor may be in a text that was there before. Click or type into a control in the window you mean first, then press the key.";
const UNKNOWN: &str = "The app doesn't say which of its windows is in use, so nothing was sent. Click or type into a control first, then press the key.";

/// What they did so shortly before a step of ours counts as done after it.
const BEFORE: Duration = Duration::from_secs(2);

/// What we have done in the app, by window.
#[derive(Default)]
pub(crate) struct Ours {
    /// Those that were there when we first came to it. None before that.
    first: Option<HashSet<i64>>,
    /// Where something was used, and when that step began. The last one at the end.
    used: Vec<(El, Moment)>,
    /// The app is a new process that a step of ours started, or a step of ours opened something in it.
    started: bool,
    /// How many windows, and tabs in the one in use, there were as our last key or menu command went.
    had: Option<(El, usize, usize)>,
}

/// What is asked of a window before a key goes there.
#[derive(Clone, Copy, Debug)]
struct Asked {
    /// When we used it last, and when they did.
    ours: Option<Moment>,
    theirs: Option<Moment>,
    /// Whether we used it last of all.
    last: bool,
    /// Whether they did anything in the app since we came to it.
    in_app: bool,
    /// Whether it was there before us.
    old: bool,
    /// Whether we used anything in the app, or started it.
    any: bool,
    started: bool,
}

fn may(w: Asked) -> Result<(), &'static str> {
    if !w.any && !w.started {
        return Err(NOTHING);
    }
    if w.theirs.is_some_and(|at| w.ours.is_none_or(|ours| Moment(at.0 + BEFORE) > ours)) {
        return Err(THEIRS);
    }
    if !w.last && w.in_app {
        return Err(ANOTHER);
    }
    if w.old && w.ours.is_none() { Err(ANOTHER) } else { Ok(()) }
}

impl Ours {
    /// Of an app that a step of ours has just started, so nothing in it was there before.
    pub(crate) fn started() -> Ours {
        Ours { first: Some(HashSet::new()), started: true, ..Ours::default() }
    }

    /// Nothing is ours any more until something is used again.
    fn ends(&mut self) {
        (self.used, self.started, self.had) = (Vec::new(), false, None);
    }
}

impl Session {
    /// The window that this is in.
    pub(crate) fn window_of(&self, c: &Control, until: Moment) -> Option<El> {
        around(self.kept.el(c.id)?.get("AXWindow", until).ok()?.element()?, until).ok()
    }

    /// Something in this window was used by a step that began then. If it isn't known which one, nothing is ours.
    pub(crate) fn used(&mut self, window: Option<El>, began: Moment) {
        let Some(window) = window else { return self.ours.ends() };
        self.ours.had = None;
        self.ours.used.retain(|(w, _)| *w != window);
        self.ours.used.push((window, began));
    }

    /// The app is looked at, or is about to be used. What it has open the first time, on any desktop, was there before us.
    pub(super) fn sees(&mut self) {
        self.ours.first.get_or_insert_with(|| windows::numbers(self.pid));
    }

    /// A step of ours is about to open something in this app, which runs already. What it has open now was there before that.
    pub(crate) fn opens(&mut self) {
        self.ours.first.get_or_insert_default().extend(windows::numbers(self.pid));
        self.ours.started = true;
    }

    fn windows(&self, until: Moment) -> Vec<El> {
        self.app.get("AXWindows", until).map(|w| w.elements()).unwrap_or_default()
    }

    /// The one that `which` names: `AXFocusedWindow` for keys, and `AXMainWindow` for a menu's command.
    fn in_use(&self, which: &'static str, until: Moment) -> Result<El, Lost> {
        around(self.app.get(which, until)?.element().ok_or(Lost::Nothing)?, until)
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

    /// Whether a key of ours may go to the window in use, or a menu's command be given there. Asked last before it is sent. `closes`: it is
    /// the one that closes a window or a tab. After that nothing is ours, as after any other that did so.
    pub(crate) fn may_send(&mut self, which: &'static str, closes: bool, until: Moment) -> Result<(), No> {
        if let Some((window, windows, tabs)) = self.ours.had.take() {
            let now = self.count(&window, until);
            if now.0 < windows || now.1 < tabs {
                self.ours.ends();
            }
        }
        let any = !self.ours.used.is_empty();
        if !any && self.ours.started && self.may_be_a_draft(until) {
            return Err(No::Cannot(DRAFT));
        }
        let had = self.in_use(which, until).ok().map(|w| (self.count(&w, until), w));
        // From here on it has to be quick, since they can go to another window at any moment.
        let window = match self.in_use(which, until) {
            Ok(window) => Some(window),
            // An app without a window takes a menu's command all the same, and there is none that it could be meant for.
            Err(Lost::Nothing) if which == "AXMainWindow" && self.windows(until).is_empty() => None,
            Err(_) => return Err(No::Cannot(UNKNOWN)),
        };
        let (uses, in_app) = theirs::uses(self.ears.key(), window.as_ref());
        // What they did in a sheet was in its window.
        let is_it = |w: &El| window.is_some() && around(w.clone(), until).ok() == window;
        let asked = Asked {
            ours: self.ours.used.iter().find(|(w, _)| Some(w) == window.as_ref()).map(|(_, at)| *at),
            theirs: uses.into_iter().filter(|(w, _)| is_it(w)).map(|(_, at)| at).max(),
            last: self.ours.used.last().is_some_and(|(w, _)| Some(w) == window.as_ref()),
            in_app: in_app.is_some(),
            old: window.as_ref().is_some_and(|w| {
                let known = w.window().zip(self.ours.first.as_ref());
                known.is_none_or(|(number, first)| first.contains(&number))
            }),
            any,
            started: self.ours.started,
        };
        let may = may(asked);
        clock::trace(&format!("may it go there: {may:?}, {asked:?}"));
        may.map_err(No::Cannot)?;
        if closes {
            self.ours.ends();
        } else {
            self.ours.had = had.map(|((windows, tabs), w)| (w, windows, tabs));
        }
        Ok(())
    }

    /// Whether the cursor is in a text that isn't empty, or it can't be told.
    fn may_be_a_draft(&self, until: Moment) -> bool {
        let focus = match self.app.get("AXFocusedUIElement", until) {
            Err(Lost::Nothing) => return false,
            focus => focus.ok().and_then(|f| f.element()),
        };
        let Some(el) = focus else { return true };
        match (el.get("AXRole", until).map(|r| r.text()), el.get("AXValue", until)) {
            (Ok(role), Ok(value)) if FIELDS.contains(&role.as_str()) => !value.text().is_empty(),
            (Ok(role), _) => {
                FIELDS.contains(&role.as_str())
                    || matches!(role.as_str(), "AXWebArea" | "AXGroup" | "AXUnknown")
            }
            _ => true,
        }
    }
}

/// This window, or the one that it is a sheet of.
fn around(mut window: El, until: Moment) -> Result<El, Lost> {
    while window.get("AXRole", until)?.text() == "AXSheet" {
        window = window.get("AXParent", until)?.element().ok_or(Lost::Unclear)?;
    }
    Ok(window)
}

/// So many things of one level are looked through for the tabs.
const MOST: usize = 40;

#[cfg(test)]
#[path = "../../tests/unit/ours.rs"]
mod tests;
