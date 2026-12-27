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
    ours: Option<Ours>,
    /// The app we have asked the system to bring back, until it is there.
    awaited: Option<(u64, Ticket)>,
}

/// The app we brought forward last.
#[derive(Clone, Copy, Debug)]
struct Ours {
    run: u64,
    ticket: Ticket,
    /// When we last asked for the front to go back.
    given_back: Option<Moment>,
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
        if let Some(ours) = self.ours.filter(|o| o.run == run) {
            let late = ours.given_back.is_none_or(|t| at.since(t) <= SETTLES);
            self.front.by = if late { Who::Us(ours.ticket) } else { touched };
            if !late {
                self.ours = None;
            }
            if self.front.by != Who::Person {
                let back = self.front.theirs.filter(|_| ours.given_back.is_some())?;
                self.awaited = Some((back, ours.ticket));
                return Some(back);
            }
        } else {
            self.front.by = match awaited {
                Some((_, ticket)) => Who::Us(ticket),
                None if known => touched,
                None => Who::Unknown,
            };
        }
        self.front.theirs = Some(run);
        None
    }

    /// Reports may have been missed, or no app is in front: at the start, after sleep or a locked screen, on
    /// another desktop. Nothing is known until [`came`](Self::came), so read the system afresh at once.
    pub fn missed(&mut self, at: Moment) {
        *self = FrontRecord { front: Front { since: at, ..Front::default() }, ..FrontRecord::default() };
    }

    /// We are about to bring this app forward, by this permit. Say so before asking the system, whose report
    /// can come at once.
    pub fn borrowing(&mut self, run: u64, ticket: Ticket) {
        // What is the person's already isn't borrowed.
        let theirs = self.front.theirs == Some(run);
        self.ours = (!theirs).then_some(Ours { run, ticket, given_back: None });
    }

    /// We are about to give the front back. Returns the app to ask the system for, if any: none when
    /// nothing is borrowed or the front is back. Until the system reports it, the record stays as it is.
    pub fn giving_back(&mut self, at: Moment) -> Option<u64> {
        let ours = self.ours.as_mut()?;
        if ours.given_back.is_some() && self.front.app != Some(ours.run) {
            return None;
        }
        let back = self.front.theirs?;
        ours.given_back = Some(at);
        self.awaited = Some((back, ours.ticket));
        Some(back)
    }
}
