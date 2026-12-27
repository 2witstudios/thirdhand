//! The platform's clock. It never goes back, and files' times can be put on it.

use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

use engine::hands::Moment;

fn start() -> &'static (Instant, Duration) {
    static START: OnceLock<(Instant, Duration)> = OnceLock::new();
    START.get_or_init(|| (Instant::now(), since_epoch(SystemTime::now())))
}

fn since_epoch(t: SystemTime) -> Duration {
    t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default()
}

pub(crate) fn now() -> Moment {
    let (began, at) = start();
    Moment(*at + began.elapsed())
}

/// When a file was written.
pub(crate) fn at(t: SystemTime) -> Moment {
    Moment(since_epoch(t))
}

/// How long there is until then.
pub(crate) fn left(until: Moment) -> Duration {
    until.since(now())
}
