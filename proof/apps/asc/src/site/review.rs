//! A build for a version, and App Review: adding, submitting, a rejection and what is answered to it.

use serde_json::{Value, json};

use super::{Refused, Site, answers, known, refuse, text};
use crate::api::review::follow;
use crate::api::rules::open;
use crate::api::store::{Store, Thing, to};

/// What App Review writes when nobody gives it other words. Long, because the real ones are.
const REJECTION: &str = include_str!("../../page/rejection.txt");

fn set(store: &mut Store, kind: &str, id: &str, name: &str, value: &str) {
    store.find(kind, id).unwrap().attributes.insert(name.to_owned(), json!(value));
}

/// The versions a submission is about.
pub(super) fn versions(store: &Store, submission: &str) -> Vec<String> {
    store.under(submission, "items").iter().map(|i| i.linked("appStoreVersion").to_owned()).collect()
}

/// What a version still needs, in the order of the pages.
fn missing(store: &mut Store, version: &Thing) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let same = |v: &&Thing| v.app == version.app && v.text("platform") == version.text("platform");
    let update = store.all("appStoreVersions").filter(same).count() > 1;
    for words in store.under(&version.id, "appStoreVersionLocalizations") {
        let locale = words.text("locale").to_owned();
        for (field, name) in
            [("description", "a description"), ("keywords", "keywords"), ("supportUrl", "a support URL")]
        {
            if words.text(field).is_empty() {
                found.push(format!("{locale}: enter {name}"));
            }
        }
        if update && words.text("whatsNew").is_empty() {
            found.push(format!("{locale}: enter what's new in this version"));
        }
        if store.under(&words.id, "placements").is_empty() {
            found.push(format!("{locale}: upload at least one screenshot"));
        }
    }
    if version.text("copyright").is_empty() {
        found.push("Enter the copyright".to_owned());
    }
    match store.find("builds", version.linked("build")) {
        None => found.push("Choose a build".to_owned()),
        Some(b) if b.links.contains_key("document") => {
            found.push("Apple is still looking at the build's encryption document".to_owned());
        }
        Some(b) if b.attributes["usesNonExemptEncryption"].is_null() => {
            found.push("Answer the export compliance questions of the build".to_owned());
        }
        Some(_) => {}
    }
    let contact = store.under(&version.id, "appStoreReviewDetail");
    let whole = |c: &Thing| {
        ["contactFirstName", "contactLastName", "contactPhone", "contactEmail"]
            .iter()
            .all(|f| !c.text(f).is_empty())
    };
    if !contact.iter().any(whole) {
        found.push("App Review Information: enter the whole contact".to_owned());
    }
    found.extend(answers::missing(store, &version.app).into_iter().map(str::to_owned));
    found
}

impl Site {
    pub(super) fn build(&self, said: &Value) -> Result<Value, Refused> {
        let mut store = self.apple.store.borrow_mut();
        let version = known(&mut store, "appStoreVersions", text(said, "version"))?;
        if text(said, "build").is_empty() {
            drop(store);
            // Goes through the API's rule that only an open version can change.
            self.api("PATCH", &["appStoreVersions", &version.id], json!({}))?;
            self.apple
                .store
                .borrow_mut()
                .find("appStoreVersions", &version.id)
                .unwrap()
                .links
                .remove("build");
            return Ok(json!({}));
        }
        let build = known(&mut store, "builds", text(said, "build"))?;
        let of = format!("{} {}", version.text("platform"), version.text("versionString"));
        if build.linked("preReleaseVersion") != of || build.text("processingState") != "VALID" {
            return refuse("build", "This build can't be used for this version");
        }
        drop(store);
        let links = json!({ "build": { "data": to("builds", &build.id) } });
        self.api("PATCH", &["appStoreVersions", &version.id], json!({ "relationships": links }))
    }

    pub(super) fn add_for_review(&self, said: &Value) -> Result<Value, Refused> {
        self.signed()?;
        let mut store = self.apple.store.borrow_mut();
        let version = known(&mut store, "appStoreVersions", text(said, "version"))?;
        if !open(version.text("appVersionState")) {
            return refuse("", "This version can't be added in this status");
        }
        if version.text("appVersionState") == "REJECTED" {
            return refuse("", "This version is in a submission with unresolved issues. Resubmit that one");
        }
        let still = missing(&mut store, &version);
        if !still.is_empty() {
            return Err(still.into_iter().map(|text| (String::new(), text)).collect());
        }
        let draft = store
            .all("reviewSubmissions")
            .find(|s| {
                s.app == version.app
                    && s.text("platform") == version.text("platform")
                    && s.text("state") == "READY_FOR_REVIEW"
            })
            .map(|s| s.id.clone());
        drop(store);
        let draft = if let Some(id) = draft {
            id
        } else {
            let app = json!({ "app": { "data": to("apps", &version.app) } });
            let about = json!({ "platform": version.text("platform") });
            let new = json!({ "attributes": about, "relationships": app });
            text(&self.api("POST", &["reviewSubmissions"], new)?, "id").to_owned()
        };
        let links = json!({ "reviewSubmission": { "data": to("reviewSubmissions", &draft) },
            "appStoreVersion": { "data": to("appStoreVersions", &version.id) } });
        self.api("POST", &["reviewSubmissionItems"], json!({ "relationships": links }))?;
        Ok(json!({ "submission": draft }))
    }

    /// Sends a draft, or sends a rejected one again.
    pub(super) fn submit(&self, said: &Value) -> Result<Value, Refused> {
        self.signed()?;
        let mut store = self.apple.store.borrow_mut();
        let submission = known(&mut store, "reviewSubmissions", text(said, "submission"))?;
        if !["READY_FOR_REVIEW", "UNRESOLVED_ISSUES"].contains(&submission.text("state")) {
            return refuse("", "This submission was sent already");
        }
        let all = versions(&store, &submission.id);
        if all.is_empty() {
            return refuse("", "There is nothing in this submission");
        }
        let mut still = Vec::new();
        for id in all {
            let version = known(&mut store, "appStoreVersions", &id)?;
            still.extend(missing(&mut store, &version).into_iter().map(|text| (String::new(), text)));
        }
        if !still.is_empty() {
            return Err(still);
        }
        drop(store);
        let about = json!({ "attributes": { "submitted": true } });
        self.api("PATCH", &["reviewSubmissions", &submission.id], about)
    }

    /// Takes a version out of a draft, which stays, or back from App Review, which ends the submission.
    pub(super) fn remove_from_review(&self, said: &Value) -> Result<Value, Refused> {
        let mut store = self.apple.store.borrow_mut();
        let submission = known(&mut store, "reviewSubmissions", text(said, "submission"))?;
        let draft = submission.text("state") == "READY_FOR_REVIEW";
        if !draft && !["WAITING_FOR_REVIEW", "IN_REVIEW"].contains(&submission.text("state")) {
            return refuse("", "This submission can't be removed now");
        }
        for id in versions(&store, &submission.id) {
            follow(&mut store, &id, if draft { "PREPARE_FOR_SUBMISSION" } else { "DEVELOPER_REJECTED" });
        }
        if draft {
            store.things.retain(|t| {
                t.kind != "reviewSubmissionItems" || t.linked("reviewSubmission") != submission.id
            });
        } else {
            set(&mut store, "reviewSubmissions", &submission.id, "state", "COMPLETE");
        }
        Ok(json!({}))
    }

    /// A file for the next reply.
    pub(super) fn attachment(&self, submission: &str, name: &str) -> Result<Value, Refused> {
        let mut store = self.apple.store.borrow_mut();
        let of = known(&mut store, "reviewSubmissions", submission)?;
        let links = json!({ "reviewSubmission": to("reviewSubmissions", &of.id) });
        Ok(json!({ "id": store.add(&of.app, "practiceAttachments", json!({ "name": name }), links) }))
    }

    pub(super) fn reply(&self, said: &Value) -> Result<Value, Refused> {
        let mut store = self.apple.store.borrow_mut();
        let of = known(&mut store, "reviewSubmissions", text(said, "submission"))?;
        if of.text("state") != "UNRESOLVED_ISSUES" {
            return refuse("", "You can reply until you resubmit");
        }
        let words = text(said, "text");
        if words.is_empty() {
            return refuse("text", "Enter a reply");
        }
        if words.chars().count() > 4000 {
            return refuse("text", "A reply can have 4000 characters at most");
        }
        let mut files = Vec::new();
        for id in said["files"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            files.push(known(&mut store, "practiceAttachments", id)?.text("name").to_owned());
        }
        message(&mut store, &of, "You", words, &files);
        Ok(json!({}))
    }

    /// App Review rejects what waits for it.
    pub(super) fn reject(&self, said: &Value) -> Result<(), Refused> {
        let mut store = self.apple.store.borrow_mut();
        let of = waiting(&store)?;
        let words = if text(said, "text").is_empty() { REJECTION } else { text(said, "text") };
        message(&mut store, &of, "Apple", words, &["Screenshot-1.png".to_owned()]);
        set(&mut store, "reviewSubmissions", &of.id, "state", "UNRESOLVED_ISSUES");
        for id in versions(&store, &of.id) {
            follow(&mut store, &id, "REJECTED");
        }
        Ok(())
    }

    /// App Review accepts what waits for it, and it goes on the store.
    pub(super) fn approve(&self) -> Result<(), Refused> {
        let mut store = self.apple.store.borrow_mut();
        let of = waiting(&store)?;
        set(&mut store, "reviewSubmissions", &of.id, "state", "COMPLETE");
        for id in versions(&store, &of.id) {
            for old in store.things.iter_mut().filter(|t| {
                t.kind == "appStoreVersions" && t.app == of.app && t.text("platform") == of.text("platform")
            }) {
                if old.text("appVersionState") == "READY_FOR_DISTRIBUTION" {
                    old.attributes.insert("appVersionState".to_owned(), json!("REPLACED_WITH_NEW_VERSION"));
                }
            }
            follow(&mut store, &id, "READY_FOR_DISTRIBUTION");
        }
        Ok(())
    }
}

fn waiting(store: &Store) -> Result<Thing, Refused> {
    let one = store.all("reviewSubmissions").find(|s| s.text("state") == "WAITING_FOR_REVIEW");
    one.cloned().map_or_else(|| refuse("", "Nothing waits for review"), Ok)
}

fn message(store: &mut Store, of: &Thing, from: &str, words: &str, files: &[String]) {
    let about = json!({ "from": from, "text": words, "files": files });
    let links = json!({ "reviewSubmission": to("reviewSubmissions", &of.id) });
    store.add(&of.app, "practiceMessages", about, links);
}
