//! Which windows of an app are the agent's. A key goes to whatever has the focus, and in an app with two windows that can
//! be a text the person is writing. So one goes only to a window that is known to be the agent's:
//! - it used something in it,
//! - or it is a dialog of such a window, whenever it came,
//! - or it opened during a step of the agent's, and the person did nothing in that app meanwhile.
//!
//! All others are the person's as far as we know, also the only window of an app. The Mac has the same rule.

use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetWindow};

use crate::desk::{self, Win, at};
use crate::{clock, ears, front, quirks};
use engine::hands::Moment;

#[derive(Default)]
pub(crate) struct Ours {
    known: Vec<isize>,
    step: Option<Step>,
}

struct Step {
    /// The windows there were before it.
    before: Vec<isize>,
    /// When it began, in the system's milliseconds.
    since: u64,
    /// Nothing while it goes on.
    end: Option<Moment>,
}

impl Ours {
    /// For an app met for the first time. If it was started for an agent, that is a step.
    pub(crate) fn new(pid: u32) -> Ours {
        let since = front::state(|s| s.opened.get(&pid).map(|o| o.1));
        let end = Some(clock::now() + quirks::STARTS);
        Ours { known: Vec::new(), step: since.map(|since| Step { before: Vec::new(), since, end }) }
    }

    /// The agent does something in the app from now on.
    pub(crate) fn begins(&mut self, pid: u32, windows: &[Win]) {
        self.look(pid, windows);
        let before = windows.iter().map(|w| w.handle).collect();
        self.step = Some(Step { before, since: ears::tick(), end: None });
    }

    /// It is done. What comes of it can come for so long.
    pub(crate) fn ends(&mut self, after: std::time::Duration) {
        if let Some(step) = self.step.as_mut().filter(|s| s.end.is_none()) {
            step.end = Some(clock::now() + after);
        }
    }

    pub(crate) fn uses(&mut self, window: isize) {
        if !self.known.contains(&window) {
            self.known.push(window);
        }
    }

    /// Notes what has opened during the step.
    pub(crate) fn look(&mut self, pid: u32, windows: &[Win]) {
        let Some(step) = &self.step else { return };
        if step.end.is_some_and(|end| clock::left(end).is_zero()) {
            self.step = None;
        } else if !ears::used_since(pid, step.since) {
            let new = windows.iter().map(|w| w.handle).filter(|w| !step.before.contains(w));
            let new: Vec<isize> = new.filter(|w| !self.known.contains(w)).collect();
            self.known.extend(new);
        }
    }

    pub(crate) fn has(&self, window: isize) -> bool {
        let owner = |w: &isize| {
            // SAFETY: takes a handle; for none it gives none.
            let owner = unsafe { GetWindow(at(*w), GW_OWNER) }.ok()?;
            (!owner.is_invalid()).then_some(owner.0 as isize)
        };
        std::iter::successors(Some(desk::root(window)), owner).any(|w| self.known.contains(&w))
    }
}
