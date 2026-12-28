//! What the pages are told. A page draws only this, and it comes late.

use app_store::check::AGE;
use app_store::lists::LANGUAGES;
use app_store::privacy::{DATA, PURPOSES};
use serde_json::{Map, Value, json};

use super::record::{BUNDLES, CATEGORIES, PEOPLE, PLATFORMS};
use super::review::versions;
use super::{Site, answers};
use crate::api::review::inside;
use crate::api::rules::{SLOTS, open};
use crate::api::store::{Store, Thing};

impl Site {
    /// What is at an address of the pages. None when there is nothing.
    pub(super) fn show(&self, path: &str) -> Option<Value> {
        // Like any look at the API, a look here lets Apple's work go on.
        self.apple.work();
        self.apple.process();
        let mut store = self.apple.store.borrow_mut();
        match path.split('/').collect::<Vec<_>>()[..] {
            ["apps"] => Some(self.apps(&store)),
            ["account"] => Some(self.account()),
            ["app", id] => {
                let app = store.find("apps", id)?.clone();
                Some(self.app(&mut store, &app))
            }
            ["pictures", words] => {
                store.find("appStoreVersionLocalizations", words)?;
                Some(pictures(&store, words))
            }
            ["messages", submission] => {
                store.find("reviewSubmissions", submission)?;
                let of = |t: &&Thing| t.linked("reviewSubmission") == submission;
                Some(store.all("practiceMessages").filter(of).map(said).collect())
            }
            _ => None,
        }
    }

    fn apps(&self, store: &Store) -> Value {
        let free = |b: &&&str| !store.all("apps").any(|a| a.text("bundleId") == **b);
        let apps: Vec<Value> = store
            .all("apps")
            .map(|a| {
                let versions = store.under(&a.id, "appStoreVersions");
                json!({ "id": a.id, "name": a.text("name"), "bundle": a.text("bundleId"),
                    "versions": versions.iter().map(said).collect::<Vec<_>>() })
            })
            .collect();
        json!({ "apps": apps, "agreement": self.agreement.get(), "may": self.may("new-app"), "platforms": PLATFORMS, "people": PEOPLE,
            "bundles": BUNDLES.iter().filter(free).collect::<Vec<_>>(),
            "languages": LANGUAGES[..] })
    }

    fn app(&self, store: &mut Store, app: &Thing) -> Value {
        let privacy = answers::privacy(store, &app.id);
        let versions_: Vec<Value> =
            store.under(&app.id, "appStoreVersions").iter().map(|v| version(store, v)).collect();
        // The one that can be changed, if there is one.
        let info = store.all("appInfos").filter(|i| i.app == app.id).max_by_key(|i| open(i.text("state")));
        let info = info.unwrap().clone();
        let names: Vec<Value> = store.under(&info.id, "appInfoLocalizations").iter().map(said).collect();
        let submissions: Vec<Value> = store
            .all("reviewSubmissions")
            .filter(|s| s.app == app.id)
            .map(|s| {
                let mut out = said(s);
                out["versions"] = json!(versions(store, &s.id));
                let draft = store.all("practiceDraft").find(|d| d.text("submission") == s.id);
                out["draft"] = json!(draft.map_or("", |d| d.text("text")));
                let item = |i: Thing| {
                    let event = store.all("appEvents").find(|e| e.id == i.linked("appEvent"));
                    json!({ "id": i.id, "state": i.text("state"), "version": i.linked("appStoreVersion"),
                        "name": event.map_or("", |e| e.text("referenceName")) })
                };
                out["items"] = inside(store, &s.id).map(item).collect();
                out
            })
            .collect();
        json!({
            "app": said(app), "agreement": self.agreement.get(), "versions": versions_,
            "may": self.may("privacy-publish"), "mayComply": self.may("compliance"),
            "compliance": answers::compliance(store, &app.id),
            "info": { "id": info.id, "editable": open(info.text("state")), "names": names,
                "category": info.linked("primaryCategory"), "categories": CATEGORIES,
                "age": store.under(&info.id, "ageRatingDeclaration").first().map(said) },
            "questions": { "age": AGE, "data": DATA, "purposes": PURPOSES,
                "encryption": answers::ENCRYPTION },
            "privacy": said(&privacy), "submissions": submissions,
        })
    }
}

fn said(thing: &Thing) -> Value {
    let mut out: Map<String, Value> = thing.attributes.clone();
    out.insert("id".to_owned(), json!(thing.id));
    Value::Object(out)
}

fn version(store: &Store, v: &Thing) -> Value {
    let mut out = said(v);
    let of = format!("{} {}", v.text("platform"), v.text("versionString"));
    let build = |b: &Thing| {
        let mut out = said(b);
        out["document"] = b.links.get("document").cloned().unwrap_or(Value::Null);
        out
    };
    let builds: Vec<Value> = store
        .all("builds")
        .filter(|b| b.app == v.app && b.linked("preReleaseVersion") == of)
        .map(build)
        .collect();
    out["editable"] = json!(open(v.text("appVersionState")));
    out["build"] = builds.iter().find(|b| b["id"] == v.linked("build")).cloned().unwrap_or(Value::Null);
    out["builds"] = json!(builds);
    out["languages"] = store.under(&v.id, "appStoreVersionLocalizations").iter().map(said).collect();
    out["contact"] = store.under(&v.id, "appStoreReviewDetail").first().map_or(Value::Null, said);
    // Nobody is ever shown it.
    if let Some(contact) = out["contact"].as_object_mut() {
        contact.remove("demoAccountPassword");
    }
    out
}

fn pictures(store: &Store, words: &str) -> Value {
    let all = store.under(words, "placements");
    let slots = SLOTS.map(|(slot, width, height)| {
        let there = all.iter().filter(|p| p.text("placementGroup") == slot && !p.linked("image").is_empty());
        let there: Vec<Value> = there
            .map(|p| {
                let image = store.all("appAssetLibraryImages").find(|i| i.id == p.linked("image"));
                json!({ "id": p.id, "name": image.map_or("", |i| i.text("fileName")) })
            })
            .collect();
        json!({ "slot": slot, "width": width, "height": height, "pictures": there })
    });
    json!(slots)
}
