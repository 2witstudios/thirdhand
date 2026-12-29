//! Whether the screen is locked, kept up to date on a thread of its own while calls run. The session mostly says so in under
//! 5 ms, but during a lock it took 184, and the person's stop has to work meanwhile.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use engine::hands::Moment;

use crate::{clock, lock, pool, quirks};

/// How long after an answer the session is asked again.
const EVERY: Duration = Duration::from_millis(100);
/// How old an answer may be. It has to be more than the slowest one and the time between two.
const HOLDS: Duration = Duration::from_millis(400);
/// How long a look waits for an answer. Then the last known counts: `act` looks for itself.
const SOON: Duration = Duration::from_millis(40);
/// The same for the first look after nobody wanted to know: the last answer can be hours old. The slowest took 184 ms.
const FIRST: Duration = Duration::from_millis(250);
/// How long nobody has to have asked for the thread to end.
const IDLE: Duration = Duration::from_secs(2);

static SCREEN: Keeps = Keeps::new(|| pool(quirks::locked));

/// Whether it is, by an answer that is at most [`HOLDS`] old, if there is one.
pub(crate) fn lately() -> bool {
    SCREEN.lately()
}

struct Keeps {
    ask: fn() -> bool,
    known: Mutex<Known>,
    rings: Condvar,
}

struct Known {
    /// The last answer, and when it was asked for.
    said: Option<(Moment, bool)>,
    /// When somebody last wanted to know.
    wanted: Option<Moment>,
    runs: bool,
}

impl Keeps {
    const fn new(ask: fn() -> bool) -> Keeps {
        let known = Known { said: None, wanted: None, runs: false };
        Keeps { ask, known: Mutex::new(known), rings: Condvar::new() }
    }

    fn lately(&'static self) -> bool {
        let now = clock::now();
        let mut known = lock(&self.known);
        known.wanted = Some(now);
        let wait = if known.runs { SOON } else { FIRST };
        if !known.runs {
            known.runs = true;
            std::thread::spawn(|| self.keeps());
        }
        let old = |k: &mut Known| k.said.is_none_or(|(at, _)| now.since(at) > HOLDS);
        let known = self.rings.wait_timeout_while(known, wait, old).unwrap_or_else(PoisonError::into_inner).0;
        known.said.is_some_and(|(_, is)| is)
    }

    fn keeps(&self) {
        loop {
            let at = clock::now();
            let is = (self.ask)();
            let mut known = lock(&self.known);
            known.said = Some((at, is));
            self.rings.notify_all();
            if known.wanted.is_none_or(|w| clock::now().since(w) > IDLE) {
                known.runs = false;
                return;
            }
            drop(known);
            std::thread::park_timeout(EVERY);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/locked.rs"]
mod tests;
