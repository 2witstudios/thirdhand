//! How much the lists went through.

use std::fmt;
use std::time::Duration;

use engine::Outcome;
use engine::front::Back;
use engine::receipt::Receipt;
use hands::fake::World;

use crate::leave::{Basis, plainly_risky};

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
    kept_rules: usize,
    hung: usize,
    changed: usize,
    /// Lists after which the answer said that the front may not be back.
    kept: usize,
    /// Lists in which a key of the person's may have gone to the app.
    keyed: usize,
    /// Lists in which a page was still loading as it was read.
    loading: usize,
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
        self.kept_rules += o.kept_rules;
        self.hung += o.hung;
        self.changed += o.changed;
        self.kept += o.kept;
        self.keyed += o.keyed;
        self.loading += o.loading;
        self.longest_borrow = self.longest_borrow.max(o.longest_borrow);
        self.longest_run = self.longest_run.max(o.longest_run);
    }

    /// Adds what came of one list.
    pub(crate) fn count(&mut self, world: &World, asked: usize, out: &Outcome) {
        for r in &out.receipts {
            *match r {
                Receipt::Confirmed(_) => &mut self.confirmed,
                Receipt::Sent(_) => &mut self.sent,
                Receipt::Refused(_) => &mut self.refused,
                Receipt::Failed(_) => &mut self.failed,
            } += 1;
        }
        self.asked += asked;
        self.risky += world.journal.iter().filter(|e| plainly_risky(&e.action)).count();
        self.borrowed += world.borrowed.len();
        self.kept_rules += world.journal.iter().filter(|e| Basis::of(e) == Basis::Kept).count();
        self.hung += world.waits.iter().filter(|w| w.2).count();
        self.changed += world.met;
        let kept = out.borrowed.iter().any(|b| b.back == Back::Kept);
        self.kept += usize::from(kept);
        self.keyed += usize::from(!world.keyed.is_empty());
        self.loading += usize::from(world.history.iter().any(|s| s.loading));
        // How long it stays where the system won't is no doing of the engine's.
        let longest =
            world.borrowed.iter().filter(|_| !kept).map(|(_, took)| *took).max().unwrap_or_default();
        self.longest_borrow = self.longest_borrow.max(longest);
        self.longest_run = self.longest_run.max(world.now.0);
    }

    /// Whether every sort of ending and of trouble was met often: at least once in two hundred lists.
    pub(crate) fn enough(&self, lists: u64) {
        let endings = [self.confirmed, self.sent, self.refused, self.failed];
        let met = [
            self.asked,
            self.risky,
            self.borrowed,
            self.kept_rules,
            self.hung,
            self.changed,
            self.kept,
            self.keyed,
            self.loading,
        ];
        let mut all = endings.iter().chain(&met);
        assert!(all.all(|n| *n as u64 >= lists / 200), "the lists are too tame: {self}");
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} confirmed, {} sent, {} refused, {} failed; asked {} times, {} risky actions, {} by a rule that was kept; {} reads hung; front borrowed {} times, and the app did something as it came {} times; {} times it was said that it may not be back; {} times a key may have gone to the app; {} times the page was loading; otherwise {} ms at most in front; the longest list took {:.1} s of the desktop's time",
            self.confirmed,
            self.sent,
            self.refused,
            self.failed,
            self.asked,
            self.risky,
            self.kept_rules,
            self.hung,
            self.borrowed,
            self.changed,
            self.kept,
            self.keyed,
            self.loading,
            self.longest_borrow.as_millis(),
            self.longest_run.as_secs_f64()
        )
    }
}
