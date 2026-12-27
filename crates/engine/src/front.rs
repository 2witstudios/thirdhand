//! Borrowing the front from the person: whose turn it is, and what is judged again when it is ours.

use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::guard::{Case, Permit, Verdict};
use crate::hands::{Action, Scope};
use crate::receipt::{Reason, Receipt};
use crate::run::{Make, Run};
use crate::watch::{Acted, Undone};

/// Held while the front is borrowed: one app at a time, or the wrong window would be given back.
pub(crate) type OneFront = Mutex<()>;

impl<'a> Run<'a> {
    /// Does in front what won't work from behind. Our turn may take a while to come, so what was judged
    /// before that is read and judged once more. The leave it had still counts, if it is the same.
    pub(crate) fn in_front(&mut self, permit: Permit, make: &Make<'_, 'a>) -> Result<Acted, Undone> {
        let leave = permit.unspent();
        let _one = self.turn().map_err(Undone::Over)?;
        self.look(Scope::Visible).map_err(Undone::Over)?;
        let action = make(self).map_err(Undone::Over)?;
        if action.commits() && !self.still_filled() {
            return Err(Undone::Changed);
        }
        let Verdict::Go(permit) = self.judge(action, leave.as_ref()) else { return Err(Undone::Changed) };
        let forward = self.forward().map_err(Undone::Over)?;
        self.watch.borrow(forward, &self.seen)?.act(permit, &self.seen)
    }

    /// Waits until the person's hands are still and no other agent has the front.
    fn turn(&mut self) -> Result<MutexGuard<'a, ()>, Receipt> {
        let patience = self.watch.now() + self.watch.limits.their_turn;
        loop {
            self.watch.until_still(patience)?;
            let one = self.one_front.lock().unwrap_or_else(PoisonError::into_inner);
            if self.watch.still() {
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
        match self.guard.judge(&self.call.caller, case, None) {
            Verdict::Go(permit) => Ok(permit),
            _ => Err(Receipt::Refused(Reason::new("The app may not be brought forward."))),
        }
    }

    /// The `front` step: looks whether the app can come forward, and has what follows done there.
    pub(crate) fn front(&mut self) -> Result<Receipt, Receipt> {
        self.stays_in_front = true;
        for _ in 0..3 {
            let _one = self.turn()?;
            let forward = self.forward()?;
            match self.watch.borrow(forward, &self.seen) {
                Ok(lease) => return Ok(lease.seen()),
                Err(Undone::Over(receipt)) => return Err(receipt),
                Err(_) => {}
            }
        }
        Err(Receipt::Failed(Reason::new("The app couldn't be brought forward.")))
    }
}
