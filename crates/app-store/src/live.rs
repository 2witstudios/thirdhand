//! Whether people can get the app now: then a change of its price or countries reaches them at once.

use serde_json::Value;

use crate::apple::Apple;
use crate::look::id;
use crate::trouble::Trouble;

/// Whether people can get the app now.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Live {
    Yes,
    No,
    /// Apple is putting it there, or shows something this tool doesn't know.
    Perhaps,
}

/// Whether any version, on any platform, is or was on the store.
pub(crate) fn live(apple: &Apple<'_>, app: &Value) -> Result<Live, Trouble> {
    // Still with the person or with App Review. Whatever isn't in either list counts as on its way.
    const NOT_YET: [&str; 11] = [
        "PREPARE_FOR_SUBMISSION",
        "READY_FOR_REVIEW",
        "WAITING_FOR_REVIEW",
        "IN_REVIEW",
        "WAITING_FOR_EXPORT_COMPLIANCE",
        "ACCEPTED",
        "PENDING_DEVELOPER_RELEASE",
        "REJECTED",
        "METADATA_REJECTED",
        "DEVELOPER_REJECTED",
        "INVALID_BINARY",
    ];
    const LIVE: [&str; 3] = ["READY_FOR_DISTRIBUTION", "READY_FOR_SALE", "REPLACED_WITH_NEW_VERSION"];
    let versions = apple.list(&format!("/v1/apps/{}/appStoreVersions", id(app)))?;
    let states: Vec<&str> =
        versions.iter().map(|v| v["attributes"]["appVersionState"].as_str().unwrap_or("")).collect();
    Ok(if states.iter().any(|s| LIVE.contains(s)) {
        Live::Yes
    } else if states.iter().all(|s| NOT_YET.contains(s)) {
        Live::No
    } else {
        Live::Perhaps
    })
}
