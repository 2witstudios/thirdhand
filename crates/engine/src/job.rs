//! What the person agreed to beforehand: which risky steps, in which apps, until when and how often.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::hands::{App, Moment};
use crate::risk::Risk;

/// An approved job. A copy shares its count, so handing it on doesn't stretch it.
#[derive(Clone, Debug)]
pub struct Job {
    /// What the person knows it by.
    pub name: String,
    /// The apps it is for, by the system's names for them.
    pub apps: Vec<String>,
    /// The kinds of risky step it covers.
    pub risks: Vec<Risk>,
    /// When it ends.
    pub until: Moment,
    left: Arc<AtomicU32>,
}

impl Job {
    /// A job for at most this many risky steps.
    pub fn new(name: &str, apps: &[&str], risks: &[Risk], until: Moment, steps: u32) -> Job {
        let apps = apps.iter().map(|&a| a.to_owned()).collect();
        Job {
            name: name.to_owned(),
            apps,
            risks: risks.to_vec(),
            until,
            left: Arc::new(AtomicU32::new(steps)),
        }
    }

    /// Whether it covers all the risks of a step, which is then counted.
    pub(crate) fn covers(&self, app: &App, risks: &[Risk], now: Moment) -> bool {
        let meant = self.apps.iter().any(|a| a.eq_ignore_ascii_case(&app.key));
        let less = |n: u32| n.checked_sub(1);
        // What can't be seen or was marked by the agent wasn't part of what the person read.
        meant
            && risks.iter().all(|r| !matches!(r, Risk::Unclear | Risk::Marked) && self.risks.contains(r))
            && now < self.until
            && self.left.fetch_update(Ordering::Relaxed, Ordering::Relaxed, less).is_ok()
    }

    /// Takes back the count of a step that wasn't done.
    pub(crate) fn unused(&self) {
        self.left.fetch_add(1, Ordering::Relaxed);
    }
}
