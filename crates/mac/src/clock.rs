//! The platform's clock. It never goes back, and files' times can be put on it.

use std::ffi::OsString;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

use engine::hands::Moment;

/// Now.
pub fn now() -> Moment {
    static START: OnceLock<(Instant, Moment)> = OnceLock::new();
    let (began, at) = START.get_or_init(|| (Instant::now(), written(SystemTime::now())));
    *at + began.elapsed()
}

/// How long the computer has been on, asleep or not. Nobody can set this clock.
pub fn uptime() -> Option<Duration> {
    unsafe extern "C" {
        fn clock_gettime_nsec_np(which: i32) -> u64;
    }
    /// `CLOCK_MONOTONIC_RAW` in `time.h`. `Instant` has the one that stands still in a sleep.
    const RAW: i32 = 4;
    // SAFETY: takes a number and gives one, 0 if there is no such clock.
    let ns = unsafe { clock_gettime_nsec_np(RAW) };
    (ns > 0).then(|| Duration::from_nanos(ns))
}

/// When a file was written.
pub fn written(at: SystemTime) -> Moment {
    Moment(at.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default())
}

/// How long there is until then.
pub fn left(until: Moment) -> Duration {
    until.since(now())
}

/// Says it on the error output, if `THIRDHAND_TRACE` is set. Never what an app shows.
pub(crate) fn trace(what: &str) {
    if traced().is_some() {
        eprintln!("{:.6} {what}", now().0.as_secs_f64());
    }
}

/// The same for each step of a read, only if it is set to `reads`: there are thousands of them.
pub(crate) fn trace_read(what: impl FnOnce() -> String) {
    if traced().is_some_and(|t| t == "reads") {
        trace(&what());
    }
}

fn traced() -> Option<&'static OsString> {
    static SET: OnceLock<Option<OsString>> = OnceLock::new();
    SET.get_or_init(|| std::env::var_os("THIRDHAND_TRACE")).as_ref()
}

static PROBED: std::sync::Mutex<Vec<(String, Duration)>> = std::sync::Mutex::new(Vec::new());

/// A question or a part of the work. It is written down as it ends.
#[derive(Debug)]
pub struct Probe(String, Instant);

impl Probe {
    /// Begins one.
    pub fn of(what: impl Into<String>) -> Probe {
        Probe(what.into(), Instant::now())
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let took = self.1.elapsed();
        if let Ok(mut all) = PROBED.lock() {
            all.push((std::mem::take(&mut self.0), took));
        }
    }
}

/// All since the last time.
pub fn probed() -> Vec<(String, Duration)> {
    PROBED.lock().map(|mut all| std::mem::take(&mut *all)).unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "../tests/unit/clock.rs"]
mod tests;
