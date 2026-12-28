//! What is told beside the receipts, most of it of the person's clicks and keys. It waits here for an answer that tells it, whatever heard it.

use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::engine::Going;
use crate::front::Back;
use crate::hands::{App, Event, What};
use crate::receipt::{Receipt, failed};
use crate::run::Run;
use crate::watch::{NOTICE, Watch};

const KEY: &str = "This wasn't done, because of the person's key that is told below.";
const KEPT: &str = "This wasn't done, because a window of the app may still be in front of the person's.";

/// By the key of the app that opened something then, or had the keyboard.
#[derive(Debug, Default)]
pub(crate) struct Clicks(Mutex<BTreeSet<(String, What)>>);

impl Clicks {
    fn all(&self) -> MutexGuard<'_, BTreeSet<(String, What)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn heard(&self, app: &App, events: &[Event]) {
        let theirs = events.iter().map(|e| e.what).filter(|what| what.to_tell().is_some());
        self.all().extend(theirs.map(|what| (app.key.clone(), what)));
    }

    /// What there is to tell in this app, with the step that a key came in. It stays if nobody will read the answer.
    pub(crate) fn told(&self, call: &Going<'_>, app: &App, step: Option<usize>) -> Vec<String> {
        if (call.cancelled)() {
            return Vec::new();
        }
        let line = |(_, what): (_, What)| match step {
            Some(n) if what == What::KeyWent => Some(format!("In step {n}: {}", what.to_tell()?)),
            _ => what.to_tell().map(str::to_owned),
        };
        self.all().extract_if(.., |(key, _)| *key == app.key).filter_map(line).collect()
    }
}

impl Watch<'_> {
    /// Listens on for a moment: only now can the platform know that a key of the person's came.
    pub(crate) fn linger(&mut self) {
        let end = self.now() + NOTICE;
        while self.now() < end && self.listen(end).is_ok() {}
    }

    /// Whether anything may still be done, by all that can be known now. Not to an app that a key of the person's may have gone to, until an answer has
    /// told that; one that isn't running yet has had none.
    pub(crate) fn go_on(&mut self) -> Result<(), Receipt> {
        self.check()?;
        self.listen(self.now())?;
        let went = self.key.is_some() || self.clicks.all().contains(&(self.app.key.clone(), What::KeyWent));
        if self.borrowed.borrow().iter().any(|b| b.back == Back::Kept) {
            return Err(failed(KEPT));
        }
        if went && self.app.running { Err(failed(KEY)) } else { Ok(()) }
    }
}

impl Run<'_> {
    /// What the person has to be told, by the answer that is about to be given. From the step on that a key of theirs came
    /// in, what only seemed to come of our steps can come of that.
    pub(crate) fn of_the_person(&mut self, receipts: &mut [Receipt]) -> Vec<String> {
        let _ = self.watch.listen(self.watch.now());
        // Also if a call to another copy of the app has told it: that one doubted nothing here.
        self.watch.clicks.all().extend(self.watch.key.map(|_| (self.watch.app.key.clone(), What::KeyWent)));
        let step = self.watch.key.map(|at| self.began.iter().rposition(|began| *began <= at));
        let from = step.map_or(receipts.len(), |step| step.unwrap_or(0));
        receipts[from..].iter_mut().for_each(Receipt::doubt);
        self.watch.clicks.told(self.call, &self.watch.app, step.flatten().map(|i| i + 1))
    }
}
