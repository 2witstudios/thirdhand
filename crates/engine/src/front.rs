//! Borrowing the front from the person: whose turn it is, and what is judged again when it is ours.

use std::time::Duration;

use crate::filled::{gone, still_filled};
use crate::guard::{Case, Permit, Verdict};
use crate::hands::{Action, Scope, Ticket};
use crate::receipt::{Reason, Receipt, failed};
use crate::rules::By;
use crate::run::{Make, Run};
use crate::still::Pause;
use crate::turns::{NoTurn, Turn, Turns};
use crate::watch::{Acted, FRONT, Judged, Lease, Seen, Undone};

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
        match self {
            Back::Returned => None,
            Back::Kept => {
                Some(" The front couldn't be given back: the app may still be in front of the person's.")
            }
            Back::NeverCame => {
                Some(" The app was asked to come forward, and the system didn't say that it did.")
            }
        }
    }
}

/// What the receipt says of a list that was opened in a short pause.
pub(crate) const HURRIED: &str = " It was opened in a short pause, since the person went on typing or clicking. A key or a Copy of theirs may have been lost, or a key may have chosen something in the list: tell them.";

/// Held while the front is borrowed: one app at a time, or the wrong window would be given back.
pub(crate) type OneFront = Turns<()>;

impl<'a> Run<'a> {
    /// Does in front what won't work from behind. Our turn may take a while to come, so what was judged
    /// before that is read and judged once more. The leave it had still counts, if it is the same.
    pub(crate) fn in_front(&mut self, permit: Permit, make: &Make<'_, 'a>) -> Result<Acted, Undone> {
        let list = matches!(permit.action(), Action::Unfold(_));
        let (_, yes) = permit.unspent();
        let front = self.may_come_forward().map_err(Undone::Over)?;
        let (_one, pause) = self.turn(list).map_err(Undone::Over)?;
        self.look(Scope::Visible).map_err(Undone::Over)?;
        let action = self.make(make).map_err(Undone::Over)?;
        let short = pause.still < self.watch.limits.still;
        // It may be something else by now, and that waits for a whole pause.
        if short && !matches!(action, Action::Unfold(_)) {
            return Err(Undone::Changed);
        }
        if action.commits() && !still_filled(&self.set, &self.seen) {
            return Err(Undone::Changed);
        }
        let began = self.watch.now();
        let Verdict::Go(permit) = self.judge(action, yes.as_ref()) else { return Err(Undone::Changed) };
        let judged = Judged { seen: self.seen.clone(), takes: self.watch.now().since(began) };
        let forward = self.forward().map_err(Undone::Over)?;
        let (app, marked, filled) = (self.watch.app.clone(), self.marked, &self.set);
        let before = self.table.noted();
        self.table.note(self.at, &front, true);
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
        let lease =
            self.watch.borrow(forward, &self.seen, pause).inspect_err(|_| self.table.take_back(before));
        let acted = lease.and_then(|lease| {
            self.table.note(self.at, permit.by(), true);
            lease.act(permit, judged, &judge).inspect_err(|_| self.table.take_back(came))
        });
        if short && self.watch.borrowed.borrow().len() > times {
            self.hurried.insert(self.at);
        }
        self.note_kept(times);
        acted
    }

    /// Notes for this step's receipt what became of the front in the borrowings since the first few.
    fn note_kept(&mut self, times: usize) {
        let since = self.watch.borrowed.borrow()[times..].iter().map(|b| b.back).collect::<Vec<_>>();
        let worst = [Back::Kept, Back::NeverCame].into_iter().find(|b| since.contains(b));
        self.kept_front.extend(worst.map(|b| (self.at, b)));
    }

    /// Waits until the person's hands are still and no other agent has the front. Never for the one
    /// while having the other. The pause can be a short one if it `opens` a list.
    fn turn(&mut self, opens: bool) -> Result<(Turn<'a, ()>, Pause), Receipt> {
        loop {
            let first = if opens { self.watch.limits.list_turn } else { self.watch.limits.their_turn };
            let pause = self.watch.until_paused(first, opens, FRONT)?;
            let one = self.one_front.take(self.watch.limits.their_turn, &|| self.watch.halted());
            let one = one.map_err(|no| match no {
                NoTurn::Halted(why) => failed(why),
                NoTurn::Taken => failed("Another agent has the front. Try again in a moment."),
            })?;
            if self.watch.unready(pause.still).is_none() {
                return Ok((one, pause));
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
            let (_one, pause) = self.turn(false)?;
            let forward = self.forward()?;
            let (times, noted) = (self.watch.borrowed.borrow().len(), self.table.noted());
            self.table.note(self.at, &by, true);
            let seen = self.watch.borrow(forward, &self.seen, pause).map(Lease::seen);
            self.note_kept(times);
            match seen {
                Ok(seen) => return Ok(seen),
                Err(undone) => {
                    self.table.take_back(noted);
                    if let Undone::Over(receipt) = undone {
                        return Err(receipt);
                    }
                }
            }
        }
        Err(Receipt::Failed(Reason::new("The app couldn't be brought forward.")))
    }
}
