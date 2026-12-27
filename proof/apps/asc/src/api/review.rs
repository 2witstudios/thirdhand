//! What happens to a version when it goes to App Review.

use serde_json::{Map, Value, json};

use super::rules::{no, open};
use super::store::{Store, Thing};
use super::{Fake, Refusal};

impl Fake {
    /// Sends a submission, for the first time or again. Returns what changes about it.
    pub(super) fn send(&self, store: &mut Store, submission: &Thing) -> Result<Map<String, Value>, Refusal> {
        let items = store.under(&submission.id, "items");
        if items.is_empty() {
            return no("STATE_ERROR", "there is nothing in this submission");
        }
        if !["READY_FOR_REVIEW", "UNRESOLVED_ISSUES"].contains(&submission.text("state")) && !self.lenient {
            return no("STATE_ERROR", "it was submitted already");
        }
        for item in items {
            let version = item.linked("appStoreVersion");
            follow(store, version, "WAITING_FOR_REVIEW");
            let build = store.find("appStoreVersions", version).unwrap().linked("build").to_owned();
            self.submitted.borrow_mut().push(format!("{version} {build}"));
        }
        let mut about = Map::new();
        about.insert("state".to_owned(), json!("WAITING_FOR_REVIEW"));
        about.insert("submittedDate".to_owned(), json!("2026-12-26T09:00:00Z"));
        Ok(about)
    }
}

/// Brings a version into a state, and the app's details with it, which are reviewed together.
pub(crate) fn follow(store: &mut Store, version: &str, state: &str) {
    let version = store.find("appStoreVersions", version).unwrap();
    version.attributes.insert("appVersionState".to_owned(), json!(state));
    let app = version.app.clone();
    let live = ["READY_FOR_DISTRIBUTION", "REPLACED_WITH_NEW_INFO"];
    let of = |t: &&mut Thing| t.kind == "appInfos" && t.app == app;
    if !store.all("appInfos").any(|t| t.app == app && !live.contains(&t.text("state"))) {
        return;
    }
    // Platforms share these details: they stay closed while another platform's version is in review.
    let busy = |v: &Thing| {
        let now = v.text("appVersionState");
        v.app == app && !open(now) && !now.starts_with("READY_FOR_D") && now != "REPLACED_WITH_NEW_VERSION"
    };
    if open(state) && store.all("appStoreVersions").any(busy) {
        return;
    }
    for info in store.things.iter_mut().filter(of) {
        if !live.contains(&info.text("state")) {
            info.attributes.insert("state".to_owned(), json!(state));
        } else if state == "READY_FOR_DISTRIBUTION" {
            info.attributes.insert("state".to_owned(), json!("REPLACED_WITH_NEW_INFO"));
        }
    }
}
