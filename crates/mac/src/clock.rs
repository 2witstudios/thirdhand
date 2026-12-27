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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_uptime_counts_from_when_the_computer_was_turned_on() {
        let said =
            std::process::Command::new("sysctl").args(["-n", "kern.boottime"]).output().unwrap().stdout;
        // "{ sec = 1700000000, usec = 0 } …"
        let said = String::from_utf8(said).unwrap();
        let on: u64 = said.split(['=', ',']).nth(1).unwrap().trim().parse().unwrap();
        let by_date = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() - on;
        // That one is moved when the date is set right, so it is only about the same.
        assert!(uptime().unwrap().as_secs().abs_diff(by_date) < 120, "{:?} and {by_date} s", uptime());
    }
}
