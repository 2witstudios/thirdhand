//! Every wait that isn't for an event, and every way round something macOS does, each with its reason.

use std::time::Duration;

/// How long to wait for the main thread to give the list of apps. It answers at once unless it is busy, and
/// nothing slow may run there; the front was reported 1 s late when something did (`docs/mac.md`).
pub(crate) const MAIN_THREAD: Duration = Duration::from_millis(250);
