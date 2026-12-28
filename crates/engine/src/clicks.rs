//! What the person has to be told of their clicks and keys. It waits here for an answer that tells it, whatever heard it.

use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::hands::{App, Event, Moment, What};
use crate::watch::{NOTICE, Watch};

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

    /// It was told in a receipt.
    pub(crate) fn forget(&self, app: &App, what: What) {
        self.all().retain(|(key, said)| *key != app.key || Some(*said) != what.of_the_person());
    }

    /// What there is to tell in this app, for the answer that is about to be given.
    pub(crate) fn told(&self, app: &App) -> Vec<&'static str> {
        self.all().extract_if(.., |(key, _)| *key == app.key).map(|(_, said)| said).collect()
    }
}

impl Watch<'_> {
    /// Listens on for a moment: only now can the platform know that a key of the person's came.
    pub(crate) fn linger(&mut self) {
        let end = self.now() + NOTICE;
        while self.now() < end && self.listen(end).is_ok() {}
    }

    /// When a key of the person's came that may have gone to the app. Whoever asks tells it.
    pub(crate) fn key_went(&mut self) -> Option<Moment> {
        let _ = self.listen(self.now());
        if self.key.is_some() {
            self.clicks.forget(&self.app, What::KeyWent);
        }
        self.key
    }

    /// What the person has to be told of their clicks in this app, by the answer that is about to be given.
    pub(crate) fn clicks(&mut self) -> Vec<&'static str> {
        // What became of one can be known only now.
        let _ = self.listen(self.now());
        self.clicks.told(&self.app)
    }
}
