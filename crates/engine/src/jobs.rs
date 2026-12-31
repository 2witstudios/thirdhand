//! What the person allowed for a job, from one call to the next.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::hands::Hands;
use crate::rules::{AT_MOST, Caller, NO_DATE, Rule, Whose};
use crate::table::Table;
use crate::view::Id;

/// How many jobs are remembered. Past that the one that was allowed something longest ago asks again.
const JOBS: usize = 100;
/// How far the two clocks may disagree on how long ago a yes was, in seconds.
const DRIFT: u64 = 60;

/// The date, which goes by the clock on the wall, and how long the computer has been on, which nobody can set.
type Clocks = (u64, Duration);

/// A yes, and what the clocks said when it was given, if it ends by itself.
#[derive(Debug)]
struct Yes {
    rule: Rule,
    given: Option<Clocks>,
}

impl Yes {
    /// Whether it still counts. If the clocks disagree, nobody can say any more how long ago it was given.
    fn lives(&self, now: Option<Clocks>) -> bool {
        let Some((then, since)) = self.given else { return true };
        let Some((date, on)) = now else { return false };
        let gone = on.as_secs().saturating_sub(since.as_secs());
        date.abs_diff(then + gone) <= DRIFT && gone < AT_MOST && date < then + AT_MOST
    }
}

/// All that the person allowed for jobs, the latest last. It ends with the process, and when they stop everything.
pub(crate) struct Jobs {
    hands: Arc<dyn Hands + Send + Sync>,
    kept: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    jobs: Vec<(String, Vec<Yes>)>,
    /// How often they stopped.
    stops: u64,
    /// What each agent typed last into the field of a window for files. Nothing at its button: it may look through it.
    typed: Vec<(Whose, Id, String)>,
    /// The windows for files that were brought somewhere for an agent, by their buttons. No stop ends that.
    steered: Vec<Id>,
}

impl Jobs {
    pub(crate) fn new(hands: Arc<dyn Hands + Send + Sync>) -> Jobs {
        Jobs { hands, kept: Mutex::default() }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn date(&self) -> u64 {
        self.hands.date()
    }

    /// What the clocks say. Nothing if there is no saying how long ago something was.
    pub(crate) fn clocks(&self) -> Option<Clocks> {
        Some((self.hands.date(), self.hands.uptime()?)).filter(|(date, _)| *date != NO_DATE)
    }

    /// Notes what an agent typed there.
    pub(crate) fn typed(&self, agent: &Whose, field: Id, text: &str) {
        let mut kept = self.kept();
        kept.typed.retain(|(whose, ..)| whose != agent);
        kept.typed.push((agent.clone(), field, text.to_owned()));
        let over = kept.typed.len().saturating_sub(JOBS);
        kept.typed.drain(..over);
    }

    pub(crate) fn has_typed(&self, agent: &Whose, field: Id, text: &str) -> bool {
        self.kept().typed.iter().any(|(whose, id, was)| whose == agent && *id == field && was == text)
    }

    /// Ends every yes.
    pub(crate) fn stop(&self) {
        let mut kept = self.kept();
        kept.jobs.clear();
        kept.typed.clear();
        kept.stops += 1;
    }

    /// How often the person has stopped everything.
    pub(crate) fn stops(&self) -> u64 {
        self.kept().stops
    }

    /// What is allowed for this caller's job, now. What has ended is gone for good.
    pub(crate) fn of(&self, caller: &Caller) -> Vec<Rule> {
        let clocks = self.clocks();
        let mut kept = self.kept();
        let Some((_, all)) = kept.jobs.iter_mut().find(|(name, _)| Some(name) == caller.job.as_ref()) else {
            return Vec::new();
        };
        all.retain(|yes| yes.lives(clocks));
        all.iter().map(|yes| yes.rule.clone()).collect()
    }

    /// Keeps what was allowed for it in a call that began after this many stops.
    pub(crate) fn keep(&self, caller: &Caller, rule: Rule, stops: u64) {
        let given = self.clocks();
        let mut kept = self.kept();
        let Some(name) = caller.job.as_ref().filter(|_| stops == kept.stops) else { return };
        if caller.until_closed && given.is_none() {
            return;
        }
        let at = kept.jobs.iter().position(|(n, _)| n == name);
        let mut job = at.map_or_else(|| (name.clone(), Vec::new()), |at| kept.jobs.remove(at));
        job.1.push(Yes { rule, given: given.filter(|_| caller.until_closed) });
        kept.jobs.push(job);
        let over = kept.jobs.len().saturating_sub(JOBS);
        kept.jobs.drain(..over);
    }
}

impl Table {
    /// Notes that this window for files is brought somewhere for an agent.
    pub(crate) fn steers(&self, open: Id) {
        self.jobs.iter().for_each(|(jobs, _)| jobs.kept().steered.push(open));
    }

    /// Whether what this window for files shows is still for the person alone: it was brought there, and they haven't let this
    /// agent look through it.
    pub(crate) fn hides(&self, open: Id) -> bool {
        let lets = self.typist().is_some_and(|(jobs, agent)| jobs.has_typed(agent, open, ""));
        !lets && self.jobs.as_ref().is_some_and(|(jobs, _)| jobs.kept().steered.contains(&open))
    }
}
