//! Borrowing the front from the person: whose turn it is, and what is judged again when it is ours.

use crate::filled::{gone, still_filled};
use crate::guard::{Case, Permit, Verdict};
use crate::hands::{Action, Scope};
use crate::receipt::{Reason, Receipt, failed};
use crate::run::{Make, Run};
use crate::turns::{NoTurn, Turn, Turns};
use crate::watch::{Acted, Judged, Lease, Seen, Undone};

/// Held while the front is borrowed: one app at a time, or the wrong window would be given back.
pub(crate) type OneFront = Turns<()>;

impl<'a> Run<'a> {
    /// Does in front what won't work from behind. Our turn may take a while to come, so what was judged
    /// before that is read and judged once more. The leave it had still counts, if it is the same.
    pub(crate) fn in_front(&mut self, permit: Permit, make: &Make<'_, 'a>) -> Result<Acted, Undone> {
        let (_, yes) = permit.unspent();
        let front = self.may_come_forward().map_err(Undone::Over)?;
        let _one = self.turn().map_err(Undone::Over)?;
        self.look(Scope::Visible).map_err(Undone::Over)?;
        let action = self.make(make).map_err(Undone::Over)?;
        if action.commits() && !self.still_filled() {
            return Err(Undone::Changed);
        }
        let began = self.watch.now();
        let Verdict::Go(permit) = self.judge(action, yes.as_ref()) else { return Err(Undone::Changed) };
        let by = [permit.by(), &front].concat();
        let judged = Judged { seen: self.seen.clone(), takes: self.watch.now().since(began) };
        let forward = self.forward().map_err(Undone::Over)?;
        let (app, marked, filled) = (self.watch.app.clone(), self.marked, &self.filled);
        let judge = |permit: Permit, view: &Seen, now| {
            let (action, yes) = permit.unspent();
            let sound = !action.commits() || still_filled(filled, view);
            let case = Case { app: app.clone(), action, view, marked, now };
            match self.guard.judge_with(self.table, case, &gone(filled, view), yes.as_ref()) {
                Verdict::Go(permit) if sound => Some(permit),
                _ => None,
            }
        };
        let times = self.watch.borrowed.borrow().len();
        let acted =
            self.watch.borrow(forward, &self.seen).and_then(|lease| lease.act(permit, judged, &judge));
        self.note_kept(times);
        if acted.is_ok() {
            self.table.note(self.at, &by, true);
        }
        acted
    }

    /// Notes for this step's receipt if the app was still in front after a borrowing since the first few.
    fn note_kept(&mut self, times: usize) {
        if self.watch.borrowed.borrow().iter().skip(times).any(|b| !b.back) {
            self.kept_front.insert(self.at);
        }
    }

    /// Waits until the person's hands are still and no other agent has the front. Never for the one
    /// while having the other.
    fn turn(&mut self) -> Result<Turn<'a, ()>, Receipt> {
        let patience = self.watch.now() + self.watch.limits.their_turn;
        loop {
            self.watch.until_still(patience)?;
            let one = self.one_front.take(self.watch.limits.their_turn, &|| self.watch.halted());
            let one = one.map_err(|no| match no {
                NoTurn::Halted(why) => failed(why),
                NoTurn::Taken => failed("Another agent has the front. Try again in a moment."),
            })?;
            if self.watch.unready().is_none() {
                return Ok(one);
            }
        }
    }

    fn forward(&self) -> Result<Permit, Receipt> {
        let case = Case {
            app: self.watch.app.clone(),
            action: Action::Front,
            view: &self.seen,
            marked: false,
            now: self.watch.now(),
        };
        match self.guard.judge(self.table, case, None) {
            Verdict::Go(permit) => Ok(permit),
            _ => Err(failed("The app may not be brought forward any more.")),
        }
    }

    /// Whether the rules let the app come forward, and which. The person may be asked, so not while anyone waits for
    /// the front.
    fn may_come_forward(&mut self) -> Result<Vec<String>, Receipt> {
        loop {
            // The agent's "risky" is about what follows.
            let marked = std::mem::take(&mut self.marked);
            let verdict = self.judge(Action::Front, None);
            self.marked = marked;
            match verdict {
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
            let _one = self.turn()?;
            let forward = self.forward()?;
            let times = self.watch.borrowed.borrow().len();
            let seen = self.watch.borrow(forward, &self.seen).map(Lease::seen);
            self.note_kept(times);
            match seen {
                Ok(seen) => {
                    self.table.note(self.at, &by, true);
                    return Ok(seen);
                }
                Err(Undone::Over(receipt)) => return Err(receipt),
                Err(_) => {}
            }
        }
        Err(Receipt::Failed(Reason::new("The app couldn't be brought forward.")))
    }
}
