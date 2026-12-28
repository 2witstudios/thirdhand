//! Waiting for the person's hands to be still.

use std::time::Duration;

use crate::hands::Person;
use crate::receipt::{Receipt, failed};
use crate::watch::{NOTICE, Watch};

const BUSY: &str = "the person is busy at the computer. Try again in a few seconds.";
const UNKNOWN: &str = "the system doesn't say which app is, so it couldn't be given back.";
const SYSTEM: &str =
    "the system is asking the person something, and nothing can come in front until they answer.";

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

    /// Waits until one can, as long as it is worth it, and says how long a pause it was. If they don't pause for the usual
    /// time and it `opens` something, the next short one will do: whoever types for minutes loses a key or two, and has
    /// the front back. That is better than no work at all. `what` says why it is needed.
    pub(crate) fn until_paused(&mut self, opens: bool, what: &str) -> Result<Duration, Receipt> {
        let (still, gap) = (self.limits.still, self.limits.gap);
        let Err(why) = self.until_still(still, what) else { return Ok(still) };
        // A shorter one helps only against their hands.
        if !opens || self.unready(gap).is_some_and(|why| why != BUSY) {
            return Err(why);
        }
        self.until_still(gap, what).map(|()| gap)
    }

    fn until_still(&mut self, still: Duration, what: &str) -> Result<(), Receipt> {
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
}
