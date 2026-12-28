//! What the hands know for the question in which window of an app a key may go. The rule itself is the engine's
//! [`Claims`]; here is only what Windows says.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use engine::claims::{Agent, Asks, Claims, Cursor, InUse};
use engine::hands::Moment;

use crate::desk::{self, Win};
use crate::{No, ears};

#[derive(Default)]
pub(crate) struct Facts {
    claims: Claims,
    /// Whose step this is.
    pub(crate) whose: Agent,
    /// The windows there were when it was last looked.
    there: BTreeSet<u64>,
    /// Where each agent used something last.
    last: BTreeMap<Agent, isize>,
    /// The last step: whose, in which window, how many tabs that had, and whether it was a key or a menu's command.
    step: Option<(Agent, isize, usize, bool)>,
}

/// A window by the number the rule knows it by.
pub(crate) fn number(window: isize) -> u64 {
    desk::in_the_way_of(window) as u64
}

fn numbers<'a>(windows: impl IntoIterator<Item = &'a Win>) -> BTreeSet<u64> {
    windows.into_iter().map(|w| number(w.handle)).collect()
}

impl Facts {
    /// All that happened since the last look, with the number of tabs in each window now.
    pub(crate) fn look(&mut self, windows: &[Win], tabs: &HashMap<isize, usize>) {
        let now = numbers(windows);
        self.there.difference(&now).for_each(|w| self.claims.gone(*w));
        self.there = now;
        let there = |window: isize| windows.iter().any(|w| w.handle == window);
        self.last.retain(|_, w| there(*w));
        if let Some((agent, window, had, key)) = self.step
            && if there(window) { tabs.get(&window).copied().unwrap_or(0) < had } else { key }
        {
            self.claims.closed(agent);
            self.step = None;
        }
        for (window, at) in ears::windows_used() {
            self.claims.person((window != 0).then_some(window as u64), at);
        }
    }

    /// From its first step on, a window that is there already isn't the agent's before it uses something in it.
    pub(crate) fn comes(&mut self, windows: &[Win]) {
        self.claims.comes(self.whose, crate::clock::now(), || numbers(windows));
    }

    /// The app is asked to open something for the agent, and has these windows.
    pub(crate) fn opens<'a>(&mut self, at: Moment, windows: impl Iterator<Item = &'a Win>) {
        self.claims.opens(self.whose, at, &numbers(windows));
    }

    /// The agent did something to a control in this window, whose number is from before: that can have closed it.
    pub(crate) fn used(&mut self, window: isize, number: u64, tabs: usize, began: Moment) {
        self.claims.used(self.whose, Some(number), began);
        self.last.insert(self.whose, window);
        self.step = Some((self.whose, window, tabs, false));
    }

    /// The window it used last, if that is still there.
    pub(crate) fn last(&self) -> Option<isize> {
        self.last.get(&self.whose).copied()
    }

    /// A key or a command went to this window.
    pub(crate) fn sent(&mut self, window: isize, tabs: usize) {
        self.step = Some((self.whose, window, tabs, true));
    }

    /// Whether a key or a command may go there. `cursor` takes time, so it is asked only where it matters.
    pub(crate) fn may(
        &mut self,
        window: isize,
        closes: bool,
        cursor: impl FnOnce() -> Cursor,
    ) -> Result<(), No> {
        let window = number(window);
        let cursor = if self.claims.wants_cursor(self.whose, window) { cursor() } else { Cursor::Unknown };
        let asks = Asks { window: InUse::Window(window), cursor, closes };
        self.claims.may(self.whose, asks).map_err(No::Cannot)
    }
}
