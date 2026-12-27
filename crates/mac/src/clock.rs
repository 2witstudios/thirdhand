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
