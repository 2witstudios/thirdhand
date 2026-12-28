//! In which window of an app a key of an agent's may go, or a menu's command. The person can have windows in the same app, with
//! their draft in one, and both go to whichever is in use there. A platform has one [`Claims`] for each run of an app and tells it
//! what it finds out. What it can't find out it says too, and that always counts for the person.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use crate::hands::Moment;

/// They did something there after the agent did.
pub const THEIRS: &str =
    "The person was in that window last. Click or type into a control there first, then press the key.";
/// Any other window that isn't known to be the agent's.
pub const ELSEWHERE: &str = "No key was sent: the app's cursor isn't known to be in the window you work in, and the person may be typing there. Click the field or a control in your window first, then press the key.";
/// The agent used nothing in this window yet, and there can be a text in it: the person's, or a name that a dialog has filled in.
pub const DRAFT: &str = "No key was sent: the cursor may be in a field that has text in it already, and you used nothing in this window yet. Click or type into the field or a control there first, then press the key.";

/// What the person did so shortly before a step counts as done after it.
pub const BEFORE: Duration = Duration::from_secs(2);
/// So many agents, and so many windows of the person's, are kept.
const MOST: usize = 64;

/// One agent, for as long as this process lives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Agent(pub u64);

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

/// A key or a menu's command that is about to go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Asks {
    /// Where it would go.
    pub window: InUse,
    /// Looked at only if [`Claims::wants_cursor`] says so.
    pub cursor: Cursor,
    /// It is known to close a window or a tab.
    pub closes: bool,
}

/// What agents and the person did in one run of an app, by window.
#[derive(Clone, Debug, Default)]
pub struct Claims {
    agents: BTreeMap<Agent, Claim>,
    /// When the person last did something in each.
    theirs: BTreeMap<u64, Moment>,
    /// The same, where it isn't known in which one.
    somewhere: Option<Moment>,
    /// The same, in any at all.
    anywhere: Option<Moment>,
}

/// What one agent did.
#[derive(Clone, Debug)]
struct Claim {
    /// When it came to the app.
    came: Moment,
    /// The windows that were there before it, or before a step of its opened something.
    old: BTreeSet<u64>,
    /// Where it used something, and when that step began.
    used: BTreeMap<u64, Moment>,
    /// It started the app, or opened something in it.
    opened: bool,
}

impl Claims {
    /// This agent is about to do something in the app, which has these windows open. Only its first time counts.
    pub fn comes(&mut self, agent: Agent, at: Moment, open: impl FnOnce() -> BTreeSet<u64>) {
        if self.agents.contains_key(&agent) {
            return;
        }
        if self.agents.len() >= MOST {
            let first = self.agents.iter().min_by_key(|(_, c)| c.came).map(|(a, _)| *a);
            first.map(|a| self.agents.remove(&a));
        }
        self.agents.insert(agent, Claim { came: at, old: open(), used: BTreeMap::new(), opened: false });
    }

    /// A step of this agent's is about to open something in the app, which has these windows open: none if the step starts it.
    pub fn opens(&mut self, agent: Agent, at: Moment, open: &BTreeSet<u64>) {
        self.comes(agent, at, BTreeSet::new);
        if let Some(claim) = self.agents.get_mut(&agent) {
            claim.old.extend(open);
            claim.opened = true;
        }
    }

    /// A step that began then did something to a control in this window. No look does, no key, and nothing that was refused. If it isn't
    /// known in which one, nothing is the agent's any more. For a click that closed a tab or a window say [`closed`](Self::closed).
    pub fn used(&mut self, agent: Agent, window: Option<u64>, began: Moment) {
        let Some(window) = window else { return self.closed(agent) };
        if let Some(claim) = self.agents.get_mut(&agent) {
            claim.used.insert(window, began);
        }
    }

    /// The person pressed a key or a button in this window.
    pub fn person(&mut self, window: Option<u64>, at: Moment) {
        self.anywhere = self.anywhere.max(Some(at));
        match window {
            Some(w) if self.theirs.len() < MOST || self.theirs.contains_key(&w) => {
                let was = self.theirs.entry(w).or_insert(at);
                *was = at.max(*was);
            }
            _ => self.somewhere = self.somewhere.max(Some(at)),
        }
    }

    /// This window is no more. Another can get its number.
    pub fn gone(&mut self, window: u64) {
        self.theirs.remove(&window);
        for claim in self.agents.values_mut() {
            claim.old.remove(&window);
            claim.used.remove(&window);
        }
    }

    /// A key, a command or a click of this agent's closed a window or a tab, and what was under it can be the person's.
    pub fn closed(&mut self, agent: Agent) {
        if let Some(claim) = self.agents.get_mut(&agent) {
            (claim.used, claim.opened) = (BTreeMap::new(), false);
        }
    }

    /// Whether [`may`](Self::may) needs to know where the cursor is, for a key to this window.
    pub fn wants_cursor(&self, agent: Agent, window: u64) -> bool {
        self.agents.get(&agent).is_some_and(|c| !c.used.contains_key(&window))
    }

    /// Whether this may go, or what the agent hears. Ask last before it goes: they can go to another window at any moment.
    pub fn may(&mut self, agent: Agent, asks: Asks) -> Result<(), &'static str> {
        let window = match asks.window {
            InUse::NoneOpen => return Ok(()),
            InUse::Unknown => return Err(ELSEWHERE),
            InUse::Window(window) => window,
        };
        let claim = self.agents.get(&agent).filter(|c| c.opened || !c.used.is_empty()).ok_or(ELSEWHERE)?;
        let ours = claim.used.get(&window);
        let theirs = self.theirs.get(&window).copied().max(self.somewhere);
        if theirs.is_some_and(|at| ours.is_none_or(|ours| at + BEFORE > *ours)) {
            return Err(THEIRS);
        }
        let is_last = ours.is_some() && ours == claim.used.values().max();
        let they_came = self.anywhere.is_some_and(|at| at + BEFORE > claim.came);
        if they_came && !is_last || ours.is_none() && claim.old.contains(&window) {
            return Err(ELSEWHERE);
        }
        // Also in one that came since: they can have opened it from another app.
        if ours.is_none() && asks.cursor != Cursor::Free {
            return Err(DRAFT);
        }
        if asks.closes {
            self.closed(agent);
        }
        Ok(())
    }
}
