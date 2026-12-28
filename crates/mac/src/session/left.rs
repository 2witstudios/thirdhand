//! Where the person left the cursor in a window of theirs. A step can need it elsewhere, or a page moves it by itself once something in it is used. So
//! it goes back at the end of the step, before the answer, and their next letter lands where they left it. The agent has a cursor of its own all the same: what had it
//! before it went back. A read tells that one, and a key goes there as one step: the cursor there, the key, the cursor back.

use engine::hands::{Action, Moment, What};
use engine::view::Id;
use objc2_core_foundation::CFBoolean;

use super::ours::number;
use super::unnamed::Unnamed;
use super::{SAFARI, Session};
use crate::act::No;
use crate::asking::FIELDS;
use crate::ax::{El, Lost, Marks, Range};
use crate::{clock, ears, front, kinds, quirks};

/// Where a step would bring the cursor away from where they left it, and nobody can tell where that is.
const UNTOLD: &str = "Nothing was done: the person left something half typed in this window, and it can't be told where their cursor was, so it couldn't go back there. What works: buttons, boxes and links, or a window of your own.";

const NONE_OF_YOURS: &str = "Nothing was sent: the cursor in this window is the person's, where they were typing. Click your field there first, then do this, or use the button for it in the window.";

/// What had the cursor, and where in its text.
#[derive(Clone, PartialEq, Debug)]
struct Spot {
    el: El,
    at: Option<Range>,
}

/// Where they left it.
struct Left {
    window: u64,
    /// Nothing if no text had it.
    spot: Option<Spot>,
    /// The same place in Safari's own words. In a text with a form of its own a place told in numbers can go to the beginning.
    marks: Option<Marks>,
    /// Something of theirs did, and it can't be told what.
    untold: bool,
    /// The step that goes on does something to that very text, so nothing there is as it was.
    same: bool,
    /// When the last step in that window began.
    step: Moment,
}

/// The agent's own.
struct Aim {
    who: u64,
    spot: Spot,
    since: Moment,
}

/// The cursor was brought here for a key, and stood at this place in the text.
pub(crate) struct Brought {
    el: El,
    at: Option<Range>,
}

enum Whose<'a> {
    Agents(&'a Aim),
    Persons,
}

/// One of each for an app, for the window that was worked in last.
#[derive(Default)]
pub(crate) struct Cursors {
    left: Option<Left>,
    aim: Option<Aim>,
}

impl Session {
    /// What has the cursor in the window that is in use, if that is this one.
    fn spot(&self, window: u64, until: Moment) -> Option<Spot> {
        if self.in_use(until) != Some(window) {
            return None;
        }
        let el = match self.app.get("AXFocusedUIElement", until) {
            Err(Lost::Nothing) => None,
            focus => Some(focus.ok()?.element()?),
        };
        let el = el.or_else(|| match self.unnamed(window, until) {
            Unnamed::Had(el) => Some(el),
            Unnamed::Untold | Unnamed::Nothing => None,
        })?;
        let at = el.range(until);
        Some(Spot { el, at })
    }

    fn in_use(&self, until: Moment) -> Option<u64> {
        number(self.app.get("AXFocusedWindow", until).ok()?.element()?, until).ok()
    }

    /// Whether they used this window since, or one that isn't known.
    fn they_were_in(&self, window: u64, since: Moment, until: Moment) -> bool {
        self.they_used(None, until).iter().any(|(w, at)| *at > since && w.is_none_or(|w| w == window))
    }

    /// A step begins in this window, or in none that is known. Before anything is done in it.
    pub(crate) fn holds_cursor(
        &mut self,
        action: &Action,
        window: Option<u64>,
        began: Moment,
        until: Moment,
    ) {
        let to_cursor = matches!(action, Action::Keys(..) | Action::Menu(_));
        let window = if to_cursor { self.in_use(until) } else { window };
        let Some(window) = window.filter(|w| self.is_theirs(*w, until)) else {
            self.cursors = Cursors::default();
            return;
        };
        let known = self.cursors.left.take().filter(|l| l.window == window);
        let known = known.filter(|l| !self.they_were_in(window, l.step, until));
        if known.is_none() {
            // They can be typing in that field by now.
            self.cursors.aim = None;
        }
        let used = if to_cursor {
            // Never what really has the cursor: in the first step that is the person's field.
            let own = self.cursors.aim.as_ref().filter(|aim| aim.who == self.ours.who());
            own.map(|aim| aim.spot.el.clone())
        } else {
            action.control().and_then(|c| self.kept.el(c.id))
        };
        let mut left = known.map(|l| Left { step: began, ..l }).unwrap_or_else(|| {
            let writes =
                |s: &Spot| s.el.get("AXRole", until).is_ok_and(|role| FIELDS.contains(&role.text().as_str()));
            let had = self.spot(window, until);
            let untold = had.is_none() && matches!(self.unnamed(window, until), Unnamed::Untold);
            let spot = had.filter(writes);
            let marks = spot.as_ref().filter(|_| self.key == SAFARI);
            let marks = marks.and_then(|s| s.el.marks(until));
            Left { window, spot, marks, untold, same: false, step: began }
        });
        left.same = used.is_some() && left.spot.as_ref().map(|s| &s.el) == used.as_ref();
        self.cursors.left = Some(left);
    }

    pub(crate) fn is_chromium(&self) -> bool {
        kinds::chromium(&self.key)
    }

    /// Whether the step that goes on is in a window of theirs, so that the cursor there isn't the agent's to move.
    pub(crate) fn in_theirs(&self) -> bool {
        self.cursors.left.is_some()
    }

    /// The step that goes on wasn't done, so what it was for isn't the agent's by it.
    pub(crate) fn not_done(&mut self) {
        self.cursors.left.iter_mut().for_each(|left| left.same = false);
    }

    /// Asked before the real cursor is brought anywhere.
    pub(crate) fn may_move_cursor(&self) -> Result<(), No> {
        let untold = self.cursors.left.as_ref().is_some_and(|left| left.untold);
        if untold { Err(No::Cannot(UNTOLD)) } else { Ok(()) }
    }

    /// This has the agent's cursor from now on, after what it wrote there, though the real one didn't move.
    pub(crate) fn aims(&mut self, el: &El, wrote: &str) {
        let end = isize::try_from(wrote.encode_utf16().count()).ok();
        let spot = Spot { el: el.clone(), at: end.map(|end| (end, 0)) };
        self.cursors.aim = Some(Aim { who: self.ours.who(), spot, since: clock::now() });
    }

    /// Whose the real cursor is while they are away from this window and it is in use. Nothing if it is the agent's as well.
    fn whose(&self, until: Moment) -> Option<Whose<'_>> {
        let left = self.cursors.left.as_ref()?;
        if self.in_use(until) != Some(left.window) || self.they_were_in(left.window, left.step, until) {
            return None;
        }
        let aim = self.cursors.aim.as_ref().filter(|aim| aim.spot.el.get("AXRole", until).is_ok());
        aim.map(Whose::Agents).or_else(|| (left.spot.is_some() || left.untold).then_some(Whose::Persons))
    }

    /// What a key or a command of this agent's is for that goes to the cursor: what has its own. Refused if only the person has one there, or another agent.
    pub(crate) fn agents_cursor(&self, until: Moment) -> Result<Option<El>, No> {
        self.cursor_is_open(until)?;
        match self.whose(until) {
            Some(Whose::Agents(aim)) => Ok(Some(aim.spot.el.clone())),
            _ => self.real_cursor(until),
        }
    }

    /// The same for a key that goes to the window and not to its cursor, as the permit says. It needn't be the agent's. `known` is whether
    /// the agent was told of one.
    pub(crate) fn cursor_beside(&self, known: bool, until: Moment) -> Result<Option<El>, No> {
        match self.agents_cursor(until) {
            Err(No::Cannot(NONE_OF_YOURS)) if known => self.real_cursor(until),
            Err(No::Cannot(NONE_OF_YOURS)) => Ok(None),
            cursor => cursor,
        }
    }

    /// The same, asked from behind for a key that needs the front, so that it isn't lent for one that is refused there.
    pub(crate) fn cursor_is_open(&self, until: Moment) -> Result<(), No> {
        match self.whose(until) {
            Some(Whose::Agents(aim)) if aim.who == self.ours.who() => Ok(()),
            Some(_) => Err(No::Cannot(NONE_OF_YOURS)),
            None => Ok(()),
        }
    }

    fn real_cursor(&self, until: Moment) -> Result<Option<El>, No> {
        match self.app.get("AXFocusedUIElement", until) {
            Err(Lost::Nothing) => Ok(None),
            focus => Ok(focus?.element()),
        }
    }

    /// Brings the real cursor to where the agent has its own, for a key that goes right after. Another agent's isn't its. Gives what a key would change there, if
    /// it had to be brought.
    pub(crate) fn brings_cursor(&mut self, to: El, until: Moment) -> Result<Option<Brought>, No> {
        let has = |s: &Session| s.app.get("AXFocusedUIElement", until).ok().and_then(|f| f.element());
        if has(self).as_ref() == Some(&to) {
            return Ok(None);
        }
        let aim = self.cursors.aim.as_ref().filter(|aim| aim.spot.el == to && aim.who == self.ours.who());
        let at = aim.ok_or(No::Changed)?.spot.at;
        self.may_move_cursor()?;
        self.takes_the_keyboard(&to, until)?;
        if to.set("AXFocused", CFBoolean::new(true), until).is_err() {
            return Err(No::Changed);
        }
        if let Some(at) = at {
            let _ = to.set_range(at, until);
        }
        let there = ears::wait(until.min(clock::now() + quirks::CURSOR), || {
            (has(self).as_ref() == Some(&to)).then_some(())
        });
        there.ok_or(No::Changed)?;
        Ok(Some(Brought { at: to.range(until), el: to }))
    }

    /// Waits until the app has done something with a key there, so that the cursor doesn't go back before it. One that changes no text shows nothing, and gets the
    /// whole time.
    pub(crate) fn key_lands(&self, brought: &Brought, until: Moment) {
        ears::wait(until.min(clock::now() + quirks::KEY_LANDS), || {
            (brought.el.range(until) != brought.at).then_some(())
        });
    }

    /// At the end of a step, and `late` at each read for a while after it, since a page can move the cursor by itself then. Not while a list is open for the agent, which can shut by
    /// it. What the agent wrote into itself isn't put back.
    pub(crate) fn returns_cursor(&mut self, late: bool, until: Moment) {
        let Some(left) = self.cursors.left.as_ref() else { return };
        if self.kept.unfolded.is_some() || clock::now().since(left.step) > quirks::COMES_OF_IT {
            return;
        }
        let (window, step, same) = (left.window, left.step, left.same);
        if self.in_use(until) != Some(window) {
            // The step opened another one, or a dialog. That has a cursor of its own, and this one keeps its.
            return;
        }
        let Some(was) = left.spot.clone() else {
            if left.untold && self.spot(window, until).is_some() {
                // A page took it by itself, and nobody knows where to put it back.
                self.cursors = Cursors::default();
                self.ears.tells(What::CursorMoved);
                return;
            }
            // The real one is the agent's, unless this step wrote without it.
            self.cursors.aim.take_if(|aim| aim.since < step);
            return;
        };
        let now = self.spot(window, until);
        if !same && now.as_ref() == Some(&was) {
            return;
        }
        if same && now.as_ref().is_some_and(|now| now.el == was.el) {
            // The agent chose the very text that they were in.
            if let Some(left) = &mut self.cursors.left {
                (left.spot, left.marks) = (now.clone(), None);
            }
            self.cursors.aim = now.map(|spot| Aim { who: self.ours.who(), spot, since: clock::now() });
            return;
        }
        if late && self.they_were_in(window, step, until) {
            // It was put back before, and they have moved it themselves since.
            self.cursors = Cursors::default();
            return;
        }
        if let Some(now) = now {
            self.cursors.aim = Some(Aim { who: self.ours.who(), spot: now, since: clock::now() });
        }
        // Last, since they can come back at any moment. Then it is theirs to put where they want it.
        let back =
            if self.takes_the_keyboard(&was.el, until).is_err() || self.they_were_in(window, step, until) {
                false
            } else {
                self.puts(&was, self.cursors.left.as_ref().and_then(|left| left.marks.as_ref()), until)
            };
        clock::trace(&format!("the cursor of theirs put back: {back}"));
        if !back {
            self.cursors = Cursors::default();
            self.ears.tells(What::CursorMoved);
        }
    }

    fn puts(&self, was: &Spot, marks: Option<&Marks>, until: Moment) -> bool {
        if was.el.set("AXFocused", CFBoolean::new(true), until).is_err() {
            return false;
        }
        let Some(at) = was.at else { return true };
        let there = || was.el.range(until) == Some(at);
        (was.el.set_range(at, until).is_ok() && there())
            || marks.is_some_and(|marks| was.el.set_marks(marks, until).is_ok() && there())
    }

    /// What a read tells of the cursor: the agent's own, or none where only the person has one. `real` is the app's word.
    pub(super) fn told_cursor(&mut self, real: Option<Id>, until: Moment) -> Option<Id> {
        let el = match self.whose(until) {
            None => return real,
            Some(Whose::Persons) => return None,
            Some(Whose::Agents(aim)) => aim.spot.el.clone(),
        };
        Some(self.kept.id(&el, false))
    }

    /// In Safari a field that is given the cursor takes the keyboard from another window that they type in.
    fn takes_the_keyboard(&self, el: &El, until: Moment) -> Result<(), No> {
        if self.key != SAFARI || !front::has(self.pid) {
            return Ok(());
        }
        let its = el.get("AXWindow", until).ok().and_then(|w| number(w.element()?, until).ok());
        if its.is_some() && its == self.in_use(until) { Ok(()) } else { Err(No::Changed) }
    }
}
