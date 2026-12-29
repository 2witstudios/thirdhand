//! Whether anything is being done, so that thirdhand is never exchanged in the middle of it, nor ends there.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// All that is being done: calls, with the questions they wait for, and the question whether to go on.
#[derive(Default)]
pub(crate) struct Work {
    now: Mutex<Now>,
    less: Condvar,
}

#[derive(Default)]
struct Now {
    running: usize,
    /// Until when nothing new may begin.
    closed: Option<Instant>,
    /// The process that wanted it so.
    by: Option<u32>,
    /// The person wants the process to end: nothing new begins any more.
    ends: bool,
}

impl Now {
    fn is_closed(&self) -> bool {
        self.closed.is_some_and(|until| Instant::now() < until)
    }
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
        if now.ends || now.is_closed() {
            return None;
        }
        now.running += 1;
        Some(Running(self))
    }

    /// Lets nothing new begin for good, and waits until the steps under way are over: all keys let go and the front given
    /// back. One takes 1.5 s at most, and 3 s is the end of it.
    pub(crate) fn end(&self) {
        let mut now = self.now();
        now.ends = true;
        drop(self.less.wait_timeout_while(now, Duration::from_secs(3), |now| now.running > 0));
    }

    /// Whether what runs has to end after the step that it is at.
    pub(crate) fn ends(&self) -> bool {
        self.now().ends
    }

    pub(crate) fn running(&self) -> usize {
        self.now().running
    }

    /// Lets nothing new begin from the first moment in which nothing runs, if that comes in this time, and for this long at
    /// `most`: whoever wanted it may never come back. Gives what `open` takes, or nothing if that moment didn't come or it
    /// is closed already; then nothing has changed. `by` is the process that wants it.
    pub(crate) fn close(&self, patience: Duration, most: Duration, by: Option<u32>) -> Option<Instant> {
        let (now, busy) = (self.now(), |now: &mut Now| now.running > 0);
        let waited = self.less.wait_timeout_while(now, patience, busy);
        let mut now = waited.unwrap_or_else(PoisonError::into_inner).0;
        if now.running > 0 || now.is_closed() {
            return None;
        }
        (now.closed, now.by) = (Some(Instant::now() + most), by);
        now.closed
    }

    /// Lets things begin again, unless somebody else has closed it since.
    pub(crate) fn open(&self, closed: Instant) {
        self.now().closed.take_if(|until| *until == closed);
    }

    /// Who wanted it so, if nothing new may begin now.
    pub(crate) fn closed_by(&self) -> Option<String> {
        let now = self.now();
        now.is_closed().then(|| now.by.map_or("a program".to_owned(), |by| format!("process {by}")))
    }
}
