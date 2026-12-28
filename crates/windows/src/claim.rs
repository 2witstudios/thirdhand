//! Which window of an app a key of an agent's may go to. A key goes to whatever has the cursor, and that can be a text the
//! person is writing. So it goes only
//! - if the person wasn't the last one to use that window,
//! - if it is the one the agent used last, or the person hasn't used the app since the agent began,
//! - and if the agent used something in the app before, or started it.
//!
//! Each agent has a claim of its own in each app. The Mac has the same rule.

use crate::desk::Win;
use crate::{No, ears, quirks};

pub(crate) struct Claim {
    /// The windows there were when the agent began. Until it uses something in one, that one isn't its own.
    first: Vec<isize>,
    /// Since when, in the system's milliseconds.
    began: u64,
    /// The app, or a window of it, was started for the agent.
    started: bool,
    /// It used something in the app.
    pub(crate) acted: bool,
    /// The windows it used something in, and when: the last at the end.
    used: Vec<(isize, u64)>,
    /// Where its last key went, and how many tabs that window had.
    sent: Option<(isize, usize)>,
}

impl Claim {
    pub(crate) fn new(windows: &[Win]) -> Claim {
        let first = windows.iter().map(|w| w.handle).collect();
        Claim { first, began: ears::tick(), started: false, acted: false, used: Vec::new(), sent: None }
    }

    /// The app was asked to start for the agent then. What it showed before is as it was.
    pub(crate) fn starts(&mut self, windows: &[Win], since: u64) {
        self.first = Claim::new(windows).first;
        (self.began, self.started) = (self.began.min(since), true);
    }

    /// The agent did something to a control in this window.
    pub(crate) fn uses(&mut self, window: isize, at: u64) {
        self.used.retain(|u| u.0 != window);
        self.used.push((window, at));
        self.acted = true;
    }

    /// The window it used last, if that is still there.
    pub(crate) fn last(&self) -> Option<isize> {
        self.used.last().map(|u| u.0)
    }

    /// A key went there. One that closes a window or a tab ends the claim: what comes up beneath is somebody's.
    pub(crate) fn sent(&mut self, window: isize, tabs: usize, closes: bool, windows: &[Win]) {
        self.sent = Some((window, tabs));
        if closes {
            self.ends(windows);
        }
    }

    fn ends(&mut self, windows: &[Win]) {
        *self = Claim { began: self.began, ..Claim::new(windows) };
    }

    /// The windows as they are now. Windows gives the number of one that is gone to another.
    pub(crate) fn now(&mut self, windows: &[Win], tabs: impl Fn(isize) -> usize) {
        let there = |window: isize| windows.iter().any(|w| w.handle == window);
        if self.sent.is_some_and(|(window, had)| !there(window) || tabs(window) < had) {
            self.ends(windows);
        }
        self.used.retain(|u| there(u.0));
        self.first.retain(|w| there(*w));
    }

    pub(crate) fn may(&self, pid: u32, window: isize) -> Result<(), No> {
        // A click of theirs just before ours can still be on its way.
        let before = |at: u64| at.saturating_sub(quirks::THEIRS.as_millis() as u64);
        let mine = self.used.iter().find(|u| u.0 == window).map(|u| u.1);
        if ears::used_in(window, before(mine.unwrap_or(self.began))) {
            return Err(No::THEIRS);
        }
        let known = mine.is_some() || !self.first.contains(&window);
        let alone = self.last() == Some(window) || !ears::used_since(pid, before(self.began));
        if known && alone && (self.acted || self.started) { Ok(()) } else { Err(No::UNSURE) }
    }
}
