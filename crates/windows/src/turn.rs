//! Whose question is shown.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// How long a stop can go unnoticed.
const LOOK: Duration = Duration::from_millis(30);

/// One question at a time. Whoever waits for their turn can still be cancelled or stopped.
pub(crate) struct Turn;
static ASKED: Mutex<bool> = Mutex::new(false);
static NEXT: Condvar = Condvar::new();

impl Turn {
    /// Nothing if it was over before their turn came.
    pub(crate) fn take(over: &dyn Fn() -> bool) -> Option<Turn> {
        let mut asked = crate::lock(&ASKED);
        while !over() {
            if !*asked {
                *asked = true;
                return Some(Turn);
            }
            let look = LOOK;
            asked = NEXT.wait_timeout(asked, look).unwrap_or_else(PoisonError::into_inner).0;
        }
        None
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
