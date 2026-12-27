//! Whether anything is being done, so that thirdhand is never exchanged in the middle of it.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// All that is being done: calls, with the questions they wait for, and the question whether to go on.
#[derive(Default)]
pub(crate) struct Work {
    now: Mutex<Now>,
    less: Condvar,
}

#[derive(Default)]
struct Now {
    running: usize,
    closed: bool,
}

/// One of them. Over when it is dropped.
pub(crate) struct Running<'w>(&'w Work);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.now().running -= 1;
        self.0.less.notify_all();
    }
}

impl Work {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Begins something, unless nothing new may begin.
    pub(crate) fn begin(&self) -> Option<Running<'_>> {
        let mut now = self.now();
        if now.closed {
            return None;
        }
        now.running += 1;
        Some(Running(self))
    }

    /// Lets nothing new begin from the first moment in which nothing runs, if that comes in this time. False if it
    /// didn't, or if it is closed already; then nothing has changed.
    pub(crate) fn close(&self, patience: Duration) -> bool {
        let (now, busy) = (self.now(), |now: &mut Now| now.running > 0);
        let waited = self.less.wait_timeout_while(now, patience, busy);
        let mut now = waited.unwrap_or_else(PoisonError::into_inner).0;
        let closes = now.running == 0 && !now.closed;
        now.closed |= closes;
        closes
    }

    /// Lets things begin again.
    pub(crate) fn open(&self) {
        self.now().closed = false;
    }
}
