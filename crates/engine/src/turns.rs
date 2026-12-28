//! Taking turns at something only one can have: an app, or the front.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long someone who waits can go without noticing that they needn't any more.
const NOTICE: Duration = Duration::from_millis(20);

/// What is taken in turns. Whoever has taken it out is the one using it.
#[derive(Debug)]
pub(crate) struct Turns<T> {
    here: Mutex<Option<T>>,
    free: Condvar,
}

/// Why it wasn't had.
pub(crate) enum NoTurn {
    /// The person or the agent ended the call.
    Halted(&'static str),
    /// Somebody else has had it all the time.
    Taken,
}

impl<T: Default> Default for Turns<T> {
    fn default() -> Turns<T> {
        Turns { here: Mutex::new(Some(T::default())), free: Condvar::new() }
    }
}

impl<T> Turns<T> {
    /// Takes it as soon as it is free, unless `halt` says why not to wait any longer.
    pub(crate) fn take(
        &self,
        patience: Duration,
        halt: &dyn Fn() -> Option<&'static str>,
    ) -> Result<Turn<'_, T>, NoTurn> {
        let mut waited = Duration::ZERO;
        let mut here = self.lock();
        loop {
            if let Some(why) = halt() {
                return Err(NoTurn::Halted(why));
            }
            if let Some(it) = here.take() {
                return Ok(Turn { of: self, it: Some(it) });
            }
            if waited >= patience {
                return Err(NoTurn::Taken);
            }
            let (back, late) = self.free.wait_timeout(here, NOTICE).unwrap_or_else(PoisonError::into_inner);
            here = back;
            if late.timed_out() {
                waited += NOTICE;
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<T>> {
        self.here.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Someone's turn. It is over when this is dropped, however the work ends.
#[derive(Debug)]
pub(crate) struct Turn<'t, T> {
    of: &'t Turns<T>,
    /// There until the end.
    it: Option<T>,
}

impl<T: Default> Turn<'_, T> {
    pub(crate) fn it(&mut self) -> &mut T {
        self.it.get_or_insert_default()
    }
}

impl<T> Drop for Turn<'_, T> {
    fn drop(&mut self) {
        *self.of.lock() = self.it.take();
        self.of.free.notify_one();
    }
}
