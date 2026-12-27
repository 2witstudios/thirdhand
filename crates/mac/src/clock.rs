//! The platform's clock. It never goes back, and files' times can be put on it.

use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

use hands::Moment;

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
    static ON: OnceLock<bool> = OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("THIRDHAND_TRACE").is_some()) {
        eprintln!("{:.3} {what}", now().0.as_secs_f64());
    }
}
