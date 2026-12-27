//! What happens to a version when it goes to App Review.

use serde_json::{Map, Value, json};

use super::rules::{no, open};
use super::store::{Store, Thing};
use super::{Fake, Refusal};

impl Fake {
    /// Something can go into a draft, but not into what was sent. A version goes into one draft only.
    pub(super) fn may_add(&self, store: &mut Store, item: &Thing) -> Result<(), Refusal> {
        let to = store.find("reviewSubmissions", item.linked("reviewSubmission")).unwrap();
        if to.text("state") != "READY_FOR_REVIEW" {
            return no("STATE_ERROR", "nothing can be added to this submission");
        }
        let version = store.find("appStoreVersions", item.linked("appStoreVersion")).unwrap();
        let state = version.text("appVersionState");
        if open(state) || (self.lenient && state == "READY_FOR_REVIEW") {
            return Ok(());
        }
        no("STATE_ERROR.INVALID_STATE", format!("not permitted in {state}"))
    }

    /// Sends a submission, for the first time or again. Returns what changes about it.
    pub(super) fn send(&self, store: &mut Store, submission: &Thing) -> Result<Map<String, Value>, Refusal> {
        let items: Vec<Thing> = inside(store, &submission.id).collect();
        if items.is_empty() {
            return no("STATE_ERROR", "there is nothing in this submission");
        }
        if !["READY_FOR_REVIEW", "UNRESOLVED_ISSUES"].contains(&submission.text("state")) {
            return no("STATE_ERROR", "it was submitted already");
        }
        if items.iter().any(|i| i.text("state") == "REJECTED" && !i.links.contains_key("resolved")) {
            return no("STATE_ERROR", "something in this submission is still rejected");
        }
        for item in items {
            let own = store.find("reviewSubmissionItems", &item.id).unwrap();
            own.links.remove("resolved");
            if own.text("state") == "REJECTED" {
                own.attributes.insert("state".to_owned(), json!("READY_FOR_REVIEW"));
            }
            let version = item.linked("appStoreVersion");
            if version.is_empty() {
                continue;
            }
            follow(store, version, "WAITING_FOR_REVIEW");
            let build = store.find("appStoreVersions", version).unwrap().linked("build").to_owned();
            self.submitted.borrow_mut().push(format!("{version} {build}"));
        }
        let mut about = Map::new();
        about.insert("state".to_owned(), json!("WAITING_FOR_REVIEW"));
        // An hour later each time.
        let before = submission.text("submittedDate").get(11..13).and_then(|h| h.parse::<u32>().ok());
        if self.renews || before.is_none() {
            let hour = before.map_or(9, |h| h + 1);
            about.insert("submittedDate".to_owned(), json!(format!("2026-12-26T{hour:02}:00:00Z")));
        }
        Ok(about)
    }

    /// Marks something rejected as mended, or takes it out for good.
    pub(super) fn settle_item(
        &self,
        store: &mut Store,
        item: &Thing,
        said: &Map<String, Value>,
    ) -> Result<(), Refusal> {
        let of = store.find("reviewSubmissions", item.linked("reviewSubmission")).unwrap().clone();
        if of.text("state") != "UNRESOLVED_ISSUES" || item.text("state") != "REJECTED" {
            return no("STATE_ERROR", "this isn't rejected");
        }
        let yes = |name: &str| said.get(name) == Some(&json!(true));
        let version = item.linked("appStoreVersion");
        let own = store.find("reviewSubmissionItems", &item.id).unwrap();
        let (state, then) = match (yes("resolved"), yes("removed")) {
            (true, false) => ("READY_FOR_REVIEW", "READY_FOR_REVIEW"),
            (false, true) => ("REMOVED", "DEVELOPER_REJECTED"),
            _ => return no("ENTITY_ERROR.ATTRIBUTE.INVALID", "resolved or removed"),
        };
        if state == "READY_FOR_REVIEW" && !self.shows_mended {
            own.links.insert("resolved".to_owned(), json!(true));
            return Ok(());
        }
        own.attributes.insert("state".to_owned(), json!(state));
        if !version.is_empty() {
            follow(store, version, then);
        }
        if inside(store, &of.id).next().is_none() {
            let of = store.find("reviewSubmissions", &of.id).unwrap();
            of.attributes.insert("state".to_owned(), json!("COMPLETE"));
        }
        Ok(())
    }
}

/// What is in a submission and wasn't taken out.
pub(crate) fn inside(store: &Store, submission: &str) -> impl Iterator<Item = Thing> + use<> {
    store.under(submission, "items").into_iter().filter(|i| i.text("state") != "REMOVED")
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
    // The details know only one kind of rejection.
    let state = if state == "METADATA_REJECTED" { "REJECTED" } else { state };
    for info in store.things.iter_mut().filter(of) {
        if !live.contains(&info.text("state")) {
            info.attributes.insert("state".to_owned(), json!(state));
        } else if state == "READY_FOR_DISTRIBUTION" {
            info.attributes.insert("state".to_owned(), json!("REPLACED_WITH_NEW_INFO"));
        }
    }
}
