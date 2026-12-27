//! How much the lists went through.

use std::fmt;
use std::time::Duration;

use engine::Outcome;
use engine::guard::Question;
use engine::receipt::Receipt;
use hands::fake::World;

use crate::truth::plainly_risky;

/// How often what happened. Lists that never get into trouble prove nothing.
#[derive(Default, Debug)]
pub(crate) struct Tally {
    confirmed: usize,
    sent: usize,
    refused: usize,
    failed: usize,
    asked: usize,
    risky: usize,
    borrowed: usize,
    longest_borrow: Duration,
    longest_run: Duration,
}

impl Tally {
    pub(crate) fn add(&mut self, o: &Tally) {
        self.confirmed += o.confirmed;
        self.sent += o.sent;
        self.refused += o.refused;
        self.failed += o.failed;
        self.asked += o.asked;
        self.risky += o.risky;
        self.borrowed += o.borrowed;
        self.longest_borrow = self.longest_borrow.max(o.longest_borrow);
        self.longest_run = self.longest_run.max(o.longest_run);
    }

    /// Adds what came of one list.
    pub(crate) fn count(&mut self, world: &World, asked: &[Question], out: &Outcome) {
        for r in &out.receipts {
            *match r {
                Receipt::Confirmed(_) => &mut self.confirmed,
                Receipt::Sent(_) => &mut self.sent,
                Receipt::Refused(_) => &mut self.refused,
                Receipt::Failed(_) => &mut self.failed,
            } += 1;
        }
        self.asked += asked.len();
        self.risky += world.journal.iter().filter(|e| plainly_risky(&e.action)).count();
        self.borrowed += world.borrowed.len();
        let longest = world.borrowed.iter().map(|(_, took)| *took).max().unwrap_or_default();
        self.longest_borrow = self.longest_borrow.max(longest);
        self.longest_run = self.longest_run.max(world.now.0);
    }

    /// Whether every sort of ending was met often.
    pub(crate) fn enough(&self) {
        let all =
            [self.confirmed, self.sent, self.refused, self.failed, self.asked, self.risky, self.borrowed];
        assert!(all.iter().all(|n| *n >= 100), "the lists are too tame: {self}");
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} confirmed, {} sent, {} refused, {} failed; asked {} times, {} risky actions; front borrowed {} times, {} ms at most; the longest list took {:.1} s of the desktop's time",
            self.confirmed,
            self.sent,
            self.refused,
            self.failed,
            self.asked,
            self.risky,
            self.borrowed,
            self.longest_borrow.as_millis(),
            self.longest_run.as_secs_f64()
        )
    }
}
