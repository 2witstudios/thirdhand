//! Apple's status of the version, in one line that always has the same form, so that a change shows by comparing it with
//! the last one. Changes nothing.

use serde_json::Value;

use crate::apple::Apple;
use crate::brief::Brief;
use crate::stand::{at, date, one_line, see, state};
use crate::trouble::Trouble;

/// In these nobody has to do anything: it is being prepared, Apple is at work, or it is through. Any other is
/// somebody's, one that nobody knows too.
const CALM: [&str; 11] = [
    "PREPARE_FOR_SUBMISSION",
    "READY_FOR_REVIEW",
    "DEVELOPER_REJECTED",
    "WAITING_FOR_REVIEW",
    "IN_REVIEW",
    "PENDING_APPLE_RELEASE",
    "PROCESSING_FOR_DISTRIBUTION",
    "READY_FOR_DISTRIBUTION",
    "REPLACED_WITH_NEW_VERSION",
    "CANCELING",
    "COMPLETING",
];

/// Says it. 4 when the person or the agent has something to do.
pub(crate) fn status(
    apple: &Apple<'_>,
    bundle_id: &str,
    apple_id: Option<&str>,
    brief: &Brief,
    say: &mut dyn FnMut(&str),
) -> u8 {
    let seen = apple.open(bundle_id, apple_id).and_then(|app| see(apple, &app, brief));
    let name = format!("{bundle_id} {}", brief.release.version);
    let (line, ends) = match seen {
        Err(e @ (Trouble::Failed(_) | Trouble::Unknown(_))) => (format!("{name}: not read. {e}"), 3),
        Err(e) => (format!("{name}: not read. {e}"), 4),
        Ok(None) => (format!("{name}: Apple has no such version"), 4),
        Ok(Some(seen)) => {
            let or_none = |s: &str| if s.is_empty() { "NONE".to_owned() } else { s.to_owned() };
            let about = seen.submission().unwrap_or(&Value::Null);
            let (version, submission) = (state(&seen.version), state(about));
            let sent = date(about).unwrap_or("NONE");
            let rejected = or_none(&seen.rejected());
            let calm = CALM.contains(&version)
                && (submission.is_empty() || CALM.contains(&at(about)))
                && rejected == "NONE";
            let (version, submission) = (or_none(version), or_none(submission));
            let line = format!(
                "{name} build {}: version {version}, submission {submission}, sent {sent}, rejected {rejected}",
                seen.build
            );
            (line, if calm { 0 } else { 4 })
        }
    };
    say(&one_line(&line));
    ends
}
