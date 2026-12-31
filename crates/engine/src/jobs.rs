//! What the person allowed for a job, from one call to the next.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::hands::Hands;
use crate::rules::{AT_MOST, Caller, NO_DATE, Rule, Whose};
use crate::table::Table;
use crate::view::{Id, View};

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
    pub(crate) hands: Arc<dyn Hands + Send + Sync>,
    kept: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    jobs: Vec<(String, Vec<Yes>)>,
    /// How often they stopped.
    stops: u64,
    /// What each agent typed last into the field of a window for files. Nothing at its button: it may look through it.
    typed: Vec<(Whose, Id, String)>,
    /// The windows for files that were brought somewhere for an agent. No stop ends that, but that the window is gone.
    steered: Vec<Steered>,
}

/// A window for files that was brought somewhere for an agent.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Steered {
    /// The run of its app.
    pub(crate) run: u64,
    pub(crate) panel: Id,
    /// Its button that opens.
    pub(crate) open: Id,
    /// Whether a look that was cut didn't have it: it can have other numbers since.
    pub(crate) lost: bool,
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
    /// Notes that the window for files with this button is brought somewhere for an agent.
    pub(crate) fn steers(&self, run: u64, open: Id, view: &View) {
        let panel = view.dialog(open).map_or(open, |all| all[0].id);
        self.notes(Steered { run, panel, open, lost: false }, true);
    }

    /// Notes how this one is now, or that it is gone.
    pub(crate) fn notes(&self, one: Steered, there: bool) {
        let Some(mut kept) = self.jobs.as_ref().map(|(jobs, _)| jobs.kept()) else { return };
        kept.steered.retain(|w| (w.run, w.panel) != (one.run, one.panel));
        kept.steered.extend(there.then_some(one));
    }

    pub(crate) fn steered(&self) -> Vec<Steered> {
        self.jobs.as_ref().map_or_else(Vec::new, |(jobs, _)| jobs.kept().steered.clone())
    }

    /// Whether the person let this agent look through the window for files with this button.
    pub(crate) fn lets(&self, open: Id) -> bool {
        self.typist().is_some_and(|(jobs, agent)| jobs.has_typed(agent, open, ""))
    }

    /// Whether what this window for files shows is still for the person alone.
    pub(crate) fn hides(&self, open: Id, view: &View) -> bool {
        let panel = view.dialog(open).map(|all| all[0].id);
        let its = |w: &Steered| w.open == open || Some(w.panel) == panel;
        !self.lets(open) && self.steered().iter().any(its)
    }
}
