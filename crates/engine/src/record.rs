//! Who is in front, kept as state and not asked for when it is needed. A platform has one
//! [`FrontRecord`] for its computer and tells it what the system reports. It never asks an app, so an
//! app that hangs can neither delay it nor be taken for the person's.
//!
//! It says only what the system said. That we asked for the front to go back doesn't make it so.

use std::time::Duration;

use crate::hands::{Moment, Ticket};

/// An app that comes forward this soon after we had it in front, or did something to it from behind, is our doing: half a
/// second, and what the report of it can be late. Once that was 183 ms.
pub const SETTLES: Duration = Duration::from_millis(750);
/// The same for one that was started, or had a file opened in it: that takes longer.
pub const STARTS: Duration = Duration::from_secs(3);
/// Whoever called an app this recently before one came forward is taken to have brought it.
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
    /// Whether the window in front is the one they had, if the app is theirs.
    pub window: Window,
}

/// Which window of the person's own app has the keyboard, where one of its others can be borrowed for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Window {
    /// The one they had, or chose since.
    #[default]
    Theirs,
    /// We asked for another, and it may still come. Or nobody can tell any more whether it is there. The platform ends
    /// it: once it can tell, when that window closes, and after [`WAKES`] at the latest.
    Asked,
    /// Another, by our doing.
    Ours,
}

/// Who brought an app to the front. Only `Us` is known for certain: no system says who it was. So nothing
/// that needs the person's leave may rest on `Person`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Who {
    /// They did something just before that can bring an app forward.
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
    /// What was so before the system itself asked the person something.
    under: Option<Front>,
    /// The app in front was ours and has ended, so the next one is what the system puts in its place.
    ended: Option<Ticket>,
}

/// An app we asked to come forward, or did something to that can make it come.
#[derive(Clone, Copy, Debug)]
struct Ours {
    run: u64,
    ticket: Ticket,
    /// Whether it did, since we asked.
    came: bool,
    /// Until when its coming forward is our doing. Not known before we give the front back.
    until: Option<Moment>,
    /// It wasn't asked to come, but something was done to it.
    behind: bool,
    /// Until when it can still come because it was asked before that. Then it isn't the person who called it.
    asked: Option<Moment>,
}

impl FrontRecord {
    /// What is known now.
    pub fn front(&self) -> Front {
        self.front
    }

    /// The system says this app is in front, in a report or because it was read afresh. `called` is how long ago the
    /// person last did something that calls this app. What calls one is in `docs/contract.md`, under "When the person has
    /// called an app". What they did after that and calls nothing doesn't change it.
    ///
    /// Returns the app to bring back to the front, if this one is there by our doing and wasn't to stay.
    #[must_use = "the app to bring back to the front"]
    pub fn came(&mut self, run: u64, at: Moment, called: Duration) -> Option<u64> {
        if self.front.app == Some(run) {
            return None;
        }
        self.ours.retain(|o| !o.behind || o.until.is_some_and(|t| at <= t));
        let (under, ended) = (self.under.take(), self.ended.take());
        if let Some(under) = under.filter(|f| f.app == Some(run)) {
            // The question is answered, and all is as it was. Whatever they pressed was meant for that.
            self.front = Front { since: at, window: self.front.window, ..under };
            let ours = *self.ours.iter().find(|o| o.run == run && o.until.is_some())?;
            return self.back_to(under.theirs.filter(|t| *t != run)?, ours.ticket);
        }
        let known = self.front.theirs.is_some();
        // What they did before the last app came was meant for that one.
        let since = at.since(self.front.since) > called;
        // Unless we had brought it: then a click on one that something was only done to still counts.
        let by_us = matches!(self.front.by, Who::Us(_));
        let called = called < TOUCHED;
        let touched = if called { Who::Person } else { Who::Itself };
        let awaited = self.awaited.take().filter(|(app, _)| *app == run);
        (self.front.app, self.front.since) = (Some(run), at);
        self.front.by = match awaited {
            Some((_, ticket)) => Who::Us(ticket),
            None if known => touched,
            None => Who::Unknown,
        };
        if let Some(i) = self.ours.iter().position(|o| o.run == run) {
            let mut ours = self.ours.remove(i);
            // One that has come already doesn't come late: if they called it, it is theirs.
            let behind = ours.behind && ours.asked.is_none_or(|t| at > t);
            let theirs = called && (since && (ours.came || behind) || behind && by_us);
            // Without knowing whose the front was, there is nobody to give it back to.
            if known && !theirs && ours.until.is_none_or(|t| at <= t) {
                self.front.by = Who::Us(ours.ticket);
                // One that was asked may have come by itself, and still do what it was asked: until it answers.
                if !ours.came && ours.behind {
                    ours.until = ours.until.map(|_| at + SETTLES);
                }
                ours.came = true;
                self.ours.insert(i, ours);
            }
            if matches!(self.front.by, Who::Us(_) | Who::Itself) {
                return self.back_to(self.front.theirs.filter(|_| ours.until.is_some())?, ours.ticket);
            }
        }
        if let (Some(ticket), Who::Itself, Some(theirs)) = (ended, self.front.by, self.front.theirs)
            && theirs != run
        {
            return self.back_to(theirs, ticket);
        }
        self.front.theirs = Some(run);
        // Which window they have there isn't known, but it isn't one that was lent in the app they left.
        if known {
            self.front.window = Window::Theirs;
        }
        None
    }

    /// Another window of the person's own app was asked for, is there, or theirs is back. Say so of the first before you
    /// ask, and of the others only once the system does. Where a window was lent, say it afresh after each [`came`](Self::came).
    pub fn window(&mut self, window: Window) {
        self.front.window = window;
    }

    fn back_to(&mut self, theirs: u64, ticket: Ticket) -> Option<u64> {
        self.awaited = Some((theirs, ticket));
        Some(theirs)
    }

    /// The person goes on in this app, which is in front by our doing and hasn't gone back yet. It is theirs from here on.
    /// Say so only for what they can have meant for it: a click made once they could see it there, or a key after a
    /// pause. Whoever was typing as it came goes on for a few keys, and those were meant for their own app, which is still
    /// to come back. While the front is lent nothing changes, nor if another app is in front by now.
    pub fn kept(&mut self, run: u64) {
        let lent = self.ours.iter().any(|o| o.run == run && o.until.is_none());
        if self.front.app == Some(run) && !lent {
            (self.front.theirs, self.front.by, self.awaited) = (Some(run), Who::Person, None);
            self.ours.retain(|o| o.run != run);
        }
    }

    /// The system itself asks the person something, and no app is in front until they have answered. Whose the front
    /// was and what is borrowed stays as it is.
    pub fn system(&mut self, at: Moment) {
        if self.front.app.is_some() {
            self.under = Some(self.front);
            self.front = Front { app: None, since: at, by: Who::Unknown, ..self.front };
        }
    }

    /// This app has ended. Say so before the report of what is in front now, if both are there.
    pub fn ended(&mut self, run: u64, at: Moment) {
        let lent = self.front.app == Some(run) && self.front.theirs != Some(run);
        // The end can be told twice, and the second time it isn't ours any more.
        self.ended = self.ours.iter().find(|o| lent && o.run == run).map(|o| o.ticket).or(self.ended);
        self.ours.retain(|o| o.run != run);
        if self.front.theirs == Some(run) {
            (self.front.theirs, self.front.window) = (None, Window::Theirs);
        }
        if self.front.app == Some(run) {
            (self.front.app, self.front.since) = (None, at);
        }
    }

    /// Reports may have been missed, or no app is in front: at the start, after sleep or a locked screen, on
    /// another desktop. Nothing is known until [`came`](Self::came), so read the system afresh at once.
    pub fn missed(&mut self, at: Moment) {
        // A window that was lent isn't known to be back.
        let window = if self.front.window == Window::Theirs { Window::Theirs } else { Window::Asked };
        self.front = Front { since: at, window, ..Front::default() };
        (self.awaited, self.under, self.ended) = (None, None, None);
        // What we asked for and didn't get can still come.
        self.ours.retain(|o| !o.came);
    }

    /// We are about to bring this app forward, by this permit. Say so before asking the system, whose report
    /// can come at once.
    pub fn borrowing(&mut self, run: u64, ticket: Ticket) {
        self.ours.retain(|o| o.run != run);
        // What is the person's already isn't borrowed.
        if self.front.theirs != Some(run) {
            self.ours.push(Ours { run, ticket, came: false, until: None, behind: false, asked: None });
        }
    }

    /// We are about to do something to this app from behind, by this permit. If it comes forward until then, that is
    /// our doing and it goes back, unless the person called it. [`SETTLES`] from now, or [`STARTS`] if it is started.
    /// One that wasn't running has no run yet: then say this just before you say that it [`came`](Self::came).
    pub fn behind(&mut self, run: u64, ticket: Ticket, until: Moment) {
        let known = |o: &Ours| o.run == run && o.until.is_none_or(|t| t >= until);
        if self.front.theirs != Some(run) && !self.ours.iter().any(known) {
            let before = self.ours.iter().find(|o| o.run == run && !o.came);
            let asked = before.and_then(|o| if o.behind { o.asked } else { o.until });
            self.ours.retain(|o| o.run != run);
            self.ours.push(Ours { run, ticket, came: false, until: Some(until), behind: true, asked });
        }
    }

    /// This app has answered something it was asked after we gave up on it. So it isn't hanging, and what it
    /// was asked before that is done: if it didn't come forward, it won't any more.
    pub fn answered(&mut self, run: u64, at: Moment) {
        for ours in self.ours.iter_mut().filter(|o| o.run == run) {
            let ends = if ours.behind { &mut ours.asked } else { &mut ours.until };
            *ends = ends.map(|t| t.min(at + SETTLES));
        }
    }

    /// We are about to give the front back. Returns the app to ask the system for, if any: none when
    /// nothing is borrowed or the front is back. Until the system reports it, the record stays as it is.
    pub fn giving_back(&mut self, at: Moment) -> Option<u64> {
        let ours = self.ours.iter_mut().rev().find(|o| !o.behind)?;
        if ours.until.is_some() && self.front.app != Some(ours.run) {
            return None;
        }
        ours.until = Some(at + if ours.came { SETTLES } else { WAKES });
        let ticket = ours.ticket;
        // Whoever had it has ended: then it is theirs as it is.
        let theirs = self.front.theirs.or(self.front.app)?;
        self.front.theirs = Some(theirs);
        self.back_to(theirs, ticket)
    }
}
