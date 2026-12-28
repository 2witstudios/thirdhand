//! Borrowing the front from the person: whose turn it is, and what is judged again when it is ours.

use std::time::Duration;

use crate::filled::{gone, still_filled};
use crate::guard::{Case, Permit, Verdict};
use crate::hands::{Action, Moment, Person, Scope, Ticket};
use crate::receipt::{Reason, Receipt, failed};
use crate::rules::By;
use crate::run::{Make, Run};
use crate::told::Told;
use crate::turns::{NoTurn, Turn, Turns};
use crate::view::Control;
use crate::watch::{Acted, Judged, Lease, NOTICE, Seen, Undone, Watch};

/// One time the front was borrowed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Borrowed {
    /// By which permit. The platform's record names the same.
    pub ticket: Ticket,
    /// The person's app at the time, by its run.
    pub from: Option<u64>,
    /// From when the app was called forward to when the system said it no longer is in front.
    pub took: Duration,
    /// What the system said of it in the end.
    pub back: Back,
}

/// Whether the front is the person's again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Back {
    /// The system says so.
    Returned,
    /// The app may still be in front.
    Kept,
    /// The system never said that the app came. An app can refuse to, and then there was nothing to give back; or the
    /// report is late, and then it goes back as soon as it is there.
    NeverCame,
}

impl Back {
    /// What the receipt says of it.
    pub(crate) fn words(self) -> Option<&'static str> {
        Some(match self {
            Back::Returned => return None,
            Back::Kept => " The front couldn't be given back: the app may still be in front of the person's.",
            Back::NeverCame => " The app was asked to come forward, and the system didn't say that it did.",
        })
    }
}

const FRONT: &str = "It works only in front";
pub(crate) const BUSY: &str = "the person is busy at the computer. Try again in a few seconds.";
const UNKNOWN: &str = "the system doesn't say which app is, so it couldn't be given back.";
const SYSTEM: &str =
    "the system is asking the person something, and nothing can come in front until they answer.";
const KEY: &str = " A key of the person's came while the app had the keyboard, and may have typed or pressed something there. Look again.";

/// Held while the front is borrowed: one app at a time, or the wrong window would be given back.
pub(crate) type OneFront = Turns<()>;

impl<'a> Run<'a> {
    /// Does what waits for the person's hands to be still: in front what won't work from behind, and from behind what only
    /// takes their keyboard for a moment. Our turn may take a while to come, so what was judged before that is read and
    /// judged once more. The leave it had still counts, if it is the same.
    pub(crate) fn in_turn(
        &mut self,
        permit: Permit,
        make: &Make<'_, 'a>,
        front: bool,
    ) -> Result<Acted, Undone> {
        let (_, yes) = permit.unspent();
        let by = self.may_come_forward().map_err(Undone::Over)?;
        let what = if front { FRONT } else { "It takes the keyboard for a moment" };
        let _one = self.turn(what).map_err(Undone::Over)?;
        self.look(Scope::Visible).map_err(Undone::Over)?;
        let action = self.make(make).map_err(Undone::Over)?;
        if action.commits() && !still_filled(&self.set, &self.seen) {
            return Err(Undone::Changed);
        }
        let began = self.watch.now();
        let Verdict::Go(mut permit) = self.judge(action, yes.as_ref()) else { return Err(Undone::Changed) };
        let forward = self.forward().map_err(Undone::Over)?;
        let before = self.table.noted();
        self.table.note(self.at, &by, true);
        if !front {
            self.table.note(self.at, permit.by(), true);
            let still = self.watch.are_still().inspect(|at| permit.pause(*at));
            let acted = still.and_then(|_| self.watch.act(permit, &self.seen));
            self.watch.linger();
            return acted.inspect_err(|_| self.table.take_back(before));
        }
        let judged = Judged { seen: self.seen.clone(), takes: self.watch.now().since(began) };
        let (app, marked, filled) = (self.watch.app.clone(), self.marked, &self.set);
        let came = self.table.noted();
        let judge = |permit: Permit, view: &Seen, now| {
            let (action, yes) = permit.unspent();
            let sound = !action.commits() || still_filled(filled, view);
            let stood = self.refs.borrow().stood(action.control());
            let gone = gone(filled, view);
            let case = Case { app: app.clone(), action, view, gone: &gone, marked, stood, now };
            let Verdict::Go(permit) = self.guard.judge(self.table, case, yes.as_ref()) else { return None };
            // It may be other rules that let it through as it is now.
            self.table.take_back(came);
            self.table.note(self.at, permit.by(), true);
            Some(permit).filter(|_| sound)
        };
        let times = self.watch.borrowed.borrow().len();
        let lease = self.watch.borrow(forward, &self.seen).inspect_err(|_| self.table.take_back(before));
        let acted = lease.and_then(|lease| {
            self.table.note(self.at, permit.by(), true);
            lease.act(permit, judged, &judge).inspect_err(|_| self.table.take_back(came))
        });
        self.note_kept(times);
        acted
    }

    /// Notes for this step's receipt what became of the front in the borrowings since the first few.
    fn note_kept(&mut self, times: usize) {
        let since = self.watch.borrowed.borrow()[times..].to_vec();
        let worst = [Back::Kept, Back::NeverCame].into_iter().find(|b| since.iter().any(|s| s.back == *b));
        self.more.extend(worst.and_then(Back::words).map(|said| (self.at, said)));
        self.watch.linger();
    }

    /// Whether a key of the person's may have gone to the app. Then the receipt of the step it came in says so, and what is
    /// different there though no step made it so. That can take a while to show. A choice or what keys did can be its doing.
    pub(crate) fn key_went(&mut self, was: &Told, receipts: &mut [Receipt]) -> bool {
        let Some(at) = self.watch.key_went() else { return false };
        let step = self.began.iter().rposition(|began| *began <= at).map_or(self.at, |i| i + 1);
        if let Some(receipt @ Receipt::Confirmed(_)) = receipts.get_mut(step - 1)
            && self.unsure.contains(&step)
        {
            *receipt = Receipt::Sent(Reason::new("What is seen can come from the person's key.").done());
        }
        let end = self.watch.now() + self.watch.limits.settle;
        let mut changed = Vec::new();
        while changed.is_empty() && self.look(Scope::Visible).is_ok() {
            let left = |id| self.set.iter().map(|f| &f.left).find(|c| c.id == id).or_else(|| was.get(id));
            let differs = |c: &&Control| left(c.id).is_some_and(|l| (&l.value, l.tick) != (&c.value, c.tick));
            let theirs =
                self.told.controls.iter().filter(|c| c.role.writes() || c.role.unfolds() || c.tick.is_some());
            let line = |c: &Control| (step, format!("changed, and not by a step: {}", c.line()));
            changed.extend(theirs.filter(differs).map(line));
            if self.watch.now() >= end || self.watch.pause(end).is_err() {
                break;
            }
        }
        let seen =
            if changed.is_empty() { " What it did can't be seen." } else { " What changed is listed below." };
        self.more.extend([(step, KEY), (step, seen)]);
        self.noted.extend(changed);
        true
    }

    /// Waits until the person's hands are still and no other agent has the front. Never for the one
    /// while having the other.
    fn turn(&mut self, what: &str) -> Result<Turn<'a, ()>, Receipt> {
        let still = self.watch.limits.still;
        loop {
            self.watch.until_still(still, what)?;
            let one = self.one_front.take(self.watch.limits.their_turn, &|| self.watch.halted());
            let one = one.map_err(|no| match no {
                NoTurn::Halted(why) => failed(why),
                NoTurn::Taken => failed("Another agent has the front. Try again in a moment."),
            })?;
            if self.watch.unready(still).is_none() {
                return Ok(one);
            }
        }
    }

    fn forward(&self) -> Result<Permit, Receipt> {
        match self.judge(Action::Front, None) {
            Verdict::Go(permit) => Ok(permit),
            _ => Err(failed("The app may not be brought forward any more.")),
        }
    }

    /// Whether the rules let the app come forward, and which. The person may be asked, so not while anyone waits for
    /// the front.
    fn may_come_forward(&mut self) -> Result<Vec<By>, Receipt> {
        loop {
            match self.judge(Action::Front, None) {
                Verdict::Go(permit) => return Ok(permit.by().to_vec()),
                Verdict::Never(no) => return Err(self.refused(no)),
                // It holds for the rest of the call.
                Verdict::Ask(question) => drop(self.ask(question)?),
            }
        }
    }

    /// The `front` step: looks whether the app can come forward, and has what follows done there.
    pub(crate) fn front(&mut self) -> Result<Receipt, Receipt> {
        let by = self.may_come_forward()?;
        self.stays_in_front = true;
        for _ in 0..3 {
            let _one = self.turn(FRONT)?;
            let forward = self.forward()?;
            let (times, noted) = (self.watch.borrowed.borrow().len(), self.table.noted());
            self.table.note(self.at, &by, true);
            let seen = self.watch.borrow(forward, &self.seen).map(Lease::seen);
            self.note_kept(times);
            match seen.inspect_err(|_| self.table.take_back(noted)) {
                Ok(seen) => return Ok(seen),
                Err(Undone::Over(receipt)) => return Err(receipt),
                Err(_) => {}
            }
        }
        Err(Receipt::Failed(Reason::new("The app couldn't be brought forward.")))
    }
}

impl Watch<'_> {
    /// Why no app can come in front now, if none can: the person's hands have to be still for so long, and it has to be
    /// known whom to give the front back to.
    pub(crate) fn unready(&self, still: Duration) -> Option<&'static str> {
        let Person { front, idle } = self.person();
        match (front.theirs, front.app) {
            (None, _) => Some(UNKNOWN),
            (_, None) => Some(SYSTEM),
            _ => (idle < still).then_some(BUSY),
        }
    }

    /// Waits until one can, as long as it is worth it. `what` says why that is needed.
    pub(crate) fn until_still(&mut self, still: Duration, what: &str) -> Result<(), Receipt> {
        let patience = self.now() + self.limits.their_turn;
        while let Some(why) = self.unready(still) {
            if self.now() >= patience {
                return Err(failed(format!("{what}, and {why}")));
            }
            let rest = still.saturating_sub(self.person().idle);
            let rest = if why == BUSY { rest.max(Duration::from_millis(1)) } else { NOTICE };
            self.pause(self.now() + rest)?;
        }
        Ok(())
    }

    /// Since when it is known that the person's hands are still.
    pub(crate) fn are_still(&self) -> Result<Moment, Undone> {
        let now = self.now();
        if self.unready(self.limits.still).is_some() { Err(Undone::Changed) } else { Ok(now) }
    }
}
