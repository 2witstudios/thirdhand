//! Who is in front, kept as state and not asked for when it is needed. A platform has one
//! [`FrontRecord`] for its computer and tells it what the system reports. It never asks an app, so an
//! app that hangs can neither delay it nor be taken for the person's.
//!
//! It says only what the system said. That we asked for the front to go back doesn't make it so.

use std::time::Duration;

use crate::hands::{Moment, Ticket};

/// An app we had in front that comes forward this soon after is still our doing.
pub const SETTLES: Duration = Duration::from_millis(500);
/// Whoever touched the computer this recently before an app came forward is taken to have brought it.
pub const TOUCHED: Duration = Duration::from_secs(1);
/// Asking an app to come forward can't be taken back: one that hangs does it when it wakes, whoever has the
/// front by then. For this long after we gave up on it, that is still our doing.
pub const WAKES: Duration = Duration::from_secs(60);

/// The app in front, as the system last said. Its report comes a moment after the change.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Front {
    /// The app, by its run. `None` if it isn't known, or no app is: a locked screen, a question from the
    /// system itself.
    pub app: Option<u64>,
    /// Since when. If who brought it isn't known, since then at the latest.
    pub since: Moment,
    /// Who brought it there.
    pub by: Who,
    /// The app the person has, which is in front whenever we don't borrow it.
    pub theirs: Option<u64>,
}

/// Who brought an app to the front. Only `Us` is known for certain: no system says who it was. So nothing
/// that needs the person's leave may rest on `Person`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Who {
    /// They touched the keyboard or the mouse just before.
    Person,
    /// We did, to borrow the front or to give it back. The permit that borrowed it.
    Us(Ticket),
    /// Nobody touched anything, so the app did it itself.
    Itself,
    /// It was there when we first looked, or looked again. Treated as the person's.
    #[default]
    Unknown,
}

/// The one record of a computer.
#[derive(Clone, Debug, Default)]
pub struct FrontRecord {
    front: Front,
    /// Each app we asked to come forward, the last one last.
    ours: Vec<Ours>,
    /// The app we have asked the system to bring back, until it is there.
    awaited: Option<(u64, Ticket)>,
}

/// An app we asked to come forward.
#[derive(Clone, Copy, Debug)]
struct Ours {
    run: u64,
    ticket: Ticket,
    /// Whether it did, since we asked.
    came: bool,
    /// Until when its coming forward is our doing. Not known before we give the front back.
    until: Option<Moment>,
}

impl FrontRecord {
    /// What is known now.
    pub fn front(&self) -> Front {
        self.front
    }

    /// The system says this app is in front, in a report or because it was read afresh. `idle` is how long
    /// ago the person last touched the keyboard or the mouse.
    ///
    /// Returns the app to bring back to the front, if the one we borrowed it for came forward once more.
    #[must_use = "the app to bring back to the front"]
    pub fn came(&mut self, run: u64, at: Moment, idle: Duration) -> Option<u64> {
        if self.front.app == Some(run) {
            return None;
        }
        let known = self.front.app.is_some();
        let touched = if idle < TOUCHED { Who::Person } else { Who::Itself };
        let awaited = self.awaited.take().filter(|(app, _)| *app == run);
        (self.front.app, self.front.since) = (Some(run), at);
        self.front.by = match awaited {
            Some((_, ticket)) => Who::Us(ticket),
            None if known => touched,
            None => Who::Unknown,
        };
        if let Some(i) = self.ours.iter().position(|o| o.run == run) {
            let mut ours = self.ours.remove(i);
            // Without knowing whose the front was, there is nobody to give it back to.
            if known && ours.until.is_none_or(|t| at <= t) {
                self.front.by = Who::Us(ours.ticket);
                if !ours.came {
                    ours.until = ours.until.map(|_| at + SETTLES);
                }
                ours.came = true;
                self.ours.insert(i, ours);
            }
            if matches!(self.front.by, Who::Us(_) | Who::Itself) {
                let back = self.front.theirs.filter(|_| ours.until.is_some())?;
                self.awaited = Some((back, ours.ticket));
                return Some(back);
            }
        }
        self.front.theirs = Some(run);
        None
    }

    /// Reports may have been missed, or no app is in front: at the start, after sleep or a locked screen, on
    /// another desktop. Nothing is known until [`came`](Self::came), so read the system afresh at once.
    pub fn missed(&mut self, at: Moment) {
        self.front = Front { since: at, ..Front::default() };
        self.awaited = None;
        // What we asked for and didn't get can still come.
        self.ours.retain(|o| !o.came);
    }

    /// We are about to bring this app forward, by this permit. Say so before asking the system, whose report
    /// can come at once.
    pub fn borrowing(&mut self, run: u64, ticket: Ticket) {
        self.ours.retain(|o| o.run != run);
        // What is the person's already isn't borrowed.
        if self.front.theirs != Some(run) {
            self.ours.push(Ours { run, ticket, came: false, until: None });
        }
    }

    /// This app has answered something it was asked after we gave up on it. So it isn't hanging, and what it
    /// was asked before that is done: if it didn't come forward, it won't any more.
    pub fn answered(&mut self, run: u64, at: Moment) {
        for ours in self.ours.iter_mut().filter(|o| o.run == run && !o.came) {
            ours.until = ours.until.map(|t| t.min(at + SETTLES));
        }
    }

    /// We are about to give the front back. Returns the app to ask the system for, if any: none when
    /// nothing is borrowed or the front is back. Until the system reports it, the record stays as it is.
    pub fn giving_back(&mut self, at: Moment) -> Option<u64> {
        let ours = self.ours.last_mut()?;
        if ours.until.is_some() && self.front.app != Some(ours.run) {
            return None;
        }
        ours.until = Some(at + if ours.came { SETTLES } else { WAKES });
        let back = self.front.theirs?;
        self.awaited = Some((back, ours.ticket));
        Some(back)
    }
}
