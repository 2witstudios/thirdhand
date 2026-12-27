//! What the person allowed for a job, from one call to the next.

use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::hands::{Hands, Moment};
use crate::rules::{AT_MOST, Caller, Rule};

/// How many jobs are remembered. Past that the one that was allowed something longest ago asks again.
const JOBS: usize = 100;
/// How far the two clocks may drift apart, in seconds.
const DRIFT: u64 = 60;

/// A job, and what was allowed for it.
#[derive(Debug)]
struct Job {
    name: String,
    rules: Vec<Rule>,
    /// What the clocks said when it was last looked at.
    seen: (u64, Moment),
}

impl Job {
    /// Looks at the clock. If it was set back, a yes that ends at some time has ended: nobody can say any more how long
    /// ago it was given.
    fn look(&mut self, hands: &dyn Hands) {
        let (date, now) = (hands.date(), hands.now());
        // The other clock is never set, and may stand still while the computer sleeps.
        let gone = now.since(self.seen.1).as_secs();
        let back = date < self.seen.0 || self.seen.0.saturating_add(gone) > date.saturating_add(DRIFT);
        let given = |end: u64| end <= date.saturating_add(AT_MOST);
        self.rules.retain(|r| r.until.is_none_or(|end| !back && given(end)));
        self.seen = (date, now);
    }
}

/// All that the person allowed for jobs, the latest last. It ends with the process, and when they stop everything.
#[derive(Debug, Default)]
pub(crate) struct Jobs(Mutex<Kept>);

#[derive(Debug, Default)]
struct Kept {
    jobs: Vec<Job>,
    /// How often they stopped.
    stops: u64,
}

impl Jobs {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends every yes, also those that a call which still runs would keep.
    pub(crate) fn stop(&self) {
        let mut kept = self.kept();
        kept.jobs.clear();
        kept.stops += 1;
    }

    /// What was allowed for this caller's job, and how often the person had stopped everything by now.
    pub(crate) fn of(&self, caller: &Caller, hands: &dyn Hands) -> (Vec<Rule>, u64) {
        let mut kept = self.kept();
        let stops = kept.stops;
        let job = kept.jobs.iter_mut().find(|j| Some(&j.name) == caller.job.as_ref());
        let rules = job.map(|job| {
            job.look(hands);
            job.rules.clone()
        });
        (rules.unwrap_or_default(), stops)
    }

    /// Keeps what was allowed for it in a call that began after this many stops.
    pub(crate) fn keep(&self, caller: &Caller, more: &[Rule], stops: u64, hands: &dyn Hands) {
        let mut kept = self.kept();
        let Some(name) = caller.job.as_ref().filter(|_| !more.is_empty() && stops == kept.stops) else {
            return;
        };
        let at = kept.jobs.iter().position(|j| j.name == *name);
        let new = || Job { name: name.clone(), rules: Vec::new(), seen: (hands.date(), hands.now()) };
        let mut job = at.map_or_else(new, |at| kept.jobs.remove(at));
        job.rules.extend_from_slice(more);
        job.look(hands);
        kept.jobs.push(job);
        let over = kept.jobs.len().saturating_sub(JOBS);
        kept.jobs.drain(..over);
    }
}
