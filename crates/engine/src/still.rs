//! Waiting for the person's hands to be still.

use std::time::Duration;

use crate::hands::{Moment, Person};
use crate::receipt::{Receipt, failed};
use crate::watch::{NOTICE, Watch};

pub(crate) const BUSY: &str = "the person is busy at the computer. Try again in a few seconds.";
const UNKNOWN: &str = "the system doesn't say which app is, so it couldn't be given back.";
const SYSTEM: &str =
    "the system is asking the person something, and nothing can come in front until they answer.";

/// A pause of the person's.
#[derive(Clone, Copy)]
pub(crate) struct Pause {
    /// How long their hands have been still for it.
    pub(crate) still: Duration,
    /// Until when another is waited for, if they go on too soon.
    pub(crate) end: Moment,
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

    /// Waits until one can. If they don't pause for the usual time while it waits `first`, and it `opens` something, the next
    /// short one will do: whoever types for minutes loses a key or two, and has the front back. That is better than no
    /// work at all. A step waits for their hands once, however often it is tried. `what` says why it is needed.
    pub(crate) fn until_paused(
        &mut self,
        first: Duration,
        opens: bool,
        what: &str,
    ) -> Result<Pause, Receipt> {
        let (still, gap, more) = (self.limits.still, self.limits.gap, self.limits.their_turn);
        let now = self.now();
        let whole = *self.waits.get_or_insert(now) + first;
        let end = if opens { whole + more } else { whole };
        let Err(why) = self.until_still(still, whole, what) else { return Ok(Pause { still, end }) };
        // A shorter one helps only against their hands.
        if !opens || self.unready(gap).is_some_and(|why| why != BUSY) {
            return Err(why);
        }
        self.until_still(gap, end, what).map(|()| Pause { still: gap, end })
    }

    fn until_still(&mut self, still: Duration, end: Moment, what: &str) -> Result<(), Receipt> {
        while let Some(why) = self.unready(still) {
            if self.now() >= end {
                return Err(failed(format!("{what}, and {why}")));
            }
            let rest = still.saturating_sub(self.person().idle);
            let rest = if why == BUSY { rest.max(Duration::from_millis(1)) } else { NOTICE };
            self.pause(end.min(self.now() + rest))?;
        }
        Ok(())
    }
}
