//! Whose question is shown.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// How long a stop can go unnoticed.
const LOOK: Duration = Duration::from_millis(30);

/// One question at a time. Whoever waits for their turn can still be cancelled or stopped.
pub(crate) struct Turn;
static ASKED: Mutex<bool> = Mutex::new(false);
static NEXT: Condvar = Condvar::new();
static WAITING: AtomicUsize = AtomicUsize::new(0);

/// Whether anybody waits for their turn.
pub fn others_wait() -> bool {
    WAITING.load(Ordering::SeqCst) > 0
}

/// Waits until nothing is asked and nobody waits: for what isn't a question and has the same place.
pub fn wait_for_others() {
    let mut asked = crate::lock(&ASKED);
    while *asked || others_wait() {
        asked = NEXT.wait_timeout(asked, LOOK).unwrap_or_else(PoisonError::into_inner).0;
    }
}

impl Turn {
    /// Nothing if it was over before their turn came.
    pub(crate) fn take(over: &dyn Fn() -> bool) -> Option<Turn> {
        let mut asked = crate::lock(&ASKED);
        let waits = usize::from(*asked);
        WAITING.fetch_add(waits, Ordering::SeqCst);
        let turn = loop {
            if over() {
                break None;
            }
            if !std::mem::replace(&mut *asked, true) {
                break Some(Turn);
            }
            asked = NEXT.wait_timeout(asked, LOOK).unwrap_or_else(PoisonError::into_inner).0;
        };
        WAITING.fetch_sub(waits, Ordering::SeqCst);
        turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *crate::lock(&ASKED) = false;
        NEXT.notify_one();
    }
}

#[cfg(test)]
#[path = "../tests/unit/turn.rs"]
mod tests;
