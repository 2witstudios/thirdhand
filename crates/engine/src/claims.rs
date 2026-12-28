//! In which window of an app a key of an agent's may go, or a menu's command. The person can have windows in the same app, with
//! their draft in one, and both go to whichever is in use there. A platform has one [`Claims`] for each run of an app and tells it
//! what it finds out. What it can't find out it says too, and that always counts for the person.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use crate::hands::Moment;

/// They did something there after the agent did.
pub const THEIRS: &str =
    "The person was in that window last. Click or type into a control there first, then press the key.";
/// It used another one last, or never this one, which was there before it.
pub const ANOTHER: &str = "This isn't the window you used last, and the person has been in this app since. Click or type into a control there first, then press the key.";
/// It hasn't used anything here, or not since a window or a tab closed.
pub const NOTHING: &str = "Nothing in this app was used yet. Click or type into a control in the window you mean first, then press the key.";
/// It has only opened something so far.
pub const DRAFT: &str = "The cursor may be in a text that was there before. Click or type into a control in the window you mean first, then press the key.";
/// There is no telling where it would go.
pub const UNKNOWN: &str = "The app doesn't say which of its windows is in use, so nothing was sent. Click or type into a control first, then press the key.";

/// What the person did so shortly before a step counts as done after it.
pub const BEFORE: Duration = Duration::from_secs(2);
/// So many agents, and so many windows of the person's, are kept.
const MOST: usize = 64;

/// One agent, for as long as this process lives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Agent(pub u64);

/// The window that a key would go to. One that belongs to another, such as a sheet, is given as that other one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InUse {
    /// This one.
    Window(u64),
    /// The app has none open. Only a menu's command goes there.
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
    /// Where it did so last, if that one is still there.
    last: Option<u64>,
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
        let (used, last, opened) = (BTreeMap::new(), None, false);
        self.agents.insert(agent, Claim { came: at, old: open(), used, last, opened });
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
    /// known in which one, nothing is the agent's any more.
    pub fn used(&mut self, agent: Agent, window: Option<u64>, began: Moment) {
        let Some(window) = window else { return self.closed(agent) };
        if let Some(claim) = self.agents.get_mut(&agent) {
            claim.used.insert(window, began);
            claim.last = Some(window);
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
            claim.last = claim.last.filter(|w| *w != window);
        }
    }

    /// A key or a command of this agent's closed a window or a tab, and what was under it can be the person's.
    pub fn closed(&mut self, agent: Agent) {
        if let Some(claim) = self.agents.get_mut(&agent) {
            (claim.used, claim.last, claim.opened) = (BTreeMap::new(), None, false);
        }
    }

    /// Whether [`may`](Self::may) needs to know where the cursor is.
    pub fn wants_cursor(&self, agent: Agent) -> bool {
        self.agents.get(&agent).is_some_and(|c| c.opened && c.used.is_empty())
    }

    /// Whether this may go, or what the agent hears. Ask last before it goes: they can go to another window at any moment.
    pub fn may(&mut self, agent: Agent, asks: Asks) -> Result<(), &'static str> {
        let claim = self.agents.get(&agent).filter(|c| c.opened || !c.used.is_empty()).ok_or(NOTHING)?;
        if claim.used.is_empty() && asks.cursor != Cursor::Free {
            return Err(DRAFT);
        }
        let they_came = self.anywhere.is_some_and(|at| at >= claim.came);
        match asks.window {
            InUse::Unknown => return Err(UNKNOWN),
            InUse::NoneOpen if they_came => return Err(ANOTHER),
            InUse::NoneOpen => {}
            InUse::Window(w) => {
                let ours = claim.used.get(&w);
                let theirs = self.theirs.get(&w).copied().max(self.somewhere);
                if theirs.is_some_and(|at| ours.is_none_or(|ours| at + BEFORE > *ours)) {
                    return Err(THEIRS);
                }
                if claim.last != Some(w) && they_came || ours.is_none() && claim.old.contains(&w) {
                    return Err(ANOTHER);
                }
            }
        }
        if asks.closes {
            self.closed(agent);
        }
        Ok(())
    }
}
