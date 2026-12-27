//! The platform's clock. It never goes back, and files' times can be put on it.

use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

use hands::Moment;

fn start() -> &'static (Instant, Duration) {
    static START: OnceLock<(Instant, Duration)> = OnceLock::new();
    START.get_or_init(|| (Instant::now(), since_epoch(SystemTime::now())))
}

fn since_epoch(t: SystemTime) -> Duration {
    t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default()
}

/// Temporary: where the time goes.
pub(crate) fn trace(what: &str) {
    use std::io::Write;
    let Some(book) = std::env::var_os("TRACE") else { return };
    let at = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default().as_millis();
    if let Ok(mut book) = std::fs::OpenOptions::new().create(true).append(true).open(book) {
        let _ = writeln!(book, "{at} {what}");
    }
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
