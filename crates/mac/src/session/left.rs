//! Where the person left the cursor in a window of theirs. A step can need it elsewhere, or a page moves it by itself once something in it is used. So
//! it goes back at the end of the step, before the answer, and their next letter lands where they left it. The agent has a cursor of its own all the same: what had it
//! before it went back. A read tells that one, and a key goes there as one step: the cursor there, the key, the cursor back.

use engine::hands::{Action, Moment, What};
use engine::view::Id;
use objc2_core_foundation::CFBoolean;

use super::ours::number;
use super::{SAFARI, Session};
use crate::act::No;
use crate::asking::FIELDS;
use crate::ax::{El, Lost, Range};
use crate::{clock, ears, front, kinds, quirks};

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
    /// The step that goes on does something to that very text, so nothing there is as it was.
    same: bool,
    /// When the last step in that window began.
    step: Moment,
}

/// The agent's own.
struct Aim {
    who: u64,
    window: u64,
    spot: Spot,
    since: Moment,
}

/// The cursor was brought here for a key, and stood at this place in the text.
pub(crate) struct Brought {
    el: El,
    at: Option<Range>,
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
        let el = self.app.get("AXFocusedUIElement", until).ok()?.element()?;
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
        let (used, window) = match action {
            Action::Keys(..) => (self.agents_cursor(until).ok().flatten(), self.in_use(until)),
            Action::Menu(_) => (None, self.in_use(until)),
            action => (action.control().and_then(|c| self.kept.el(c.id)), window),
        };
        let Some(window) = window.filter(|w| self.is_theirs(*w, until)) else {
            self.cursors = Cursors::default();
            return;
        };
        let known = self.cursors.left.take().filter(|l| l.window == window);
        let known = known.filter(|l| !self.they_were_in(window, l.step, until));
        let mut left = known.map(|l| Left { step: began, ..l }).unwrap_or_else(|| {
            let writes =
                |s: &Spot| s.el.get("AXRole", until).is_ok_and(|role| FIELDS.contains(&role.text().as_str()));
            Left { window, spot: self.spot(window, until).filter(writes), same: false, step: began }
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

    /// This has the agent's cursor from now on, though the real one didn't move.
    pub(crate) fn aims(&mut self, el: &El, until: Moment) {
        let Some(window) = self.cursors.left.as_ref().map(|l| l.window) else { return };
        let spot = Spot { el: el.clone(), at: el.range(until) };
        self.cursors.aim = Some(Aim { who: self.ours.who(), window, spot, since: clock::now() });
    }

    /// What has the agent's cursor, in the window that is in use. Nothing if that is the real one.
    pub(super) fn aimed(&self, until: Moment) -> Option<El> {
        let aim = self.cursors.aim.as_ref()?;
        let holds =
            self.in_use(until) == Some(aim.window) && !self.they_were_in(aim.window, aim.since, until);
        holds.then(|| aim.spot.el.clone())
    }

    /// What a key of the agent's is for: what has its cursor, or else the real one.
    pub(crate) fn agents_cursor(&self, until: Moment) -> Result<Option<El>, No> {
        if let Some(el) = self.aimed(until) {
            return Ok(Some(el));
        }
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
        let Some(was) = left.spot.clone() else {
            // The real one is the agent's, unless this step wrote without it.
            self.cursors.aim.take_if(|aim| aim.since < step);
            return;
        };
        let now = self.spot(window, until);
        if now.as_ref() == Some(&was) {
            return;
        }
        if same && now.as_ref().is_some_and(|now| now.el == was.el) {
            self.cursors.left.iter_mut().for_each(|left| left.spot.clone_from(&now));
            return;
        }
        if late && self.they_were_in(window, step, until) {
            // It was put back before, and they have moved it themselves since.
            self.cursors = Cursors::default();
            return;
        }
        if let Some(now) = now {
            self.cursors.aim = Some(Aim { who: self.ours.who(), window, spot: now, since: clock::now() });
        }
        // Last, since they can come back at any moment. Then it is theirs to put where they want it.
        let back =
            if self.takes_the_keyboard(&was.el, until).is_err() || self.they_were_in(window, step, until) {
                false
            } else {
                self.puts(&was, until)
            };
        clock::trace(&format!("the cursor of theirs put back: {back}"));
        if !back {
            self.cursors = Cursors::default();
            self.ears.tells(What::CursorMoved);
        }
    }

    fn puts(&self, was: &Spot, until: Moment) -> bool {
        let yes = CFBoolean::new(true);
        was.el.set("AXFocused", yes, until).is_ok()
            && was.at.is_none_or(|at| was.el.set_range(at, until).is_ok() && was.el.range(until) == Some(at))
    }

    /// The number of the agent's cursor for a read, if it has one of its own.
    pub(super) fn aim_id(&mut self, until: Moment) -> Option<Id> {
        let el = self.aimed(until)?;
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
