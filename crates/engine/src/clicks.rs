//! What the person has to be told of their clicks. It waits here for an answer that tells it, whatever heard it.

use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::hands::{App, Event};

/// By the key of the app that opened something then.
#[derive(Debug, Default)]
pub(crate) struct Clicks(Mutex<BTreeSet<(String, &'static str)>>);

impl Clicks {
    fn all(&self) -> MutexGuard<'_, BTreeSet<(String, &'static str)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn heard(&self, app: &App, events: &[Event]) {
        let said = events.iter().filter_map(|e| e.what.of_the_person());
        self.all().extend(said.map(|said| (app.key.clone(), said)));
    }

    /// What there is to tell in this app, for the answer that is about to be given.
    pub(crate) fn told(&self, app: &App) -> Vec<&'static str> {
        self.all().extract_if(.., |(key, _)| *key == app.key).map(|(_, said)| said).collect()
    }
}
