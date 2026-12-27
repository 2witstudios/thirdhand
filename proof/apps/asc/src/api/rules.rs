//! What Apple does with a write: what it refuses, and what else changes with it.

use serde_json::{Map, Value, json};

use super::store::{Store, Thing, to};
use super::{Fake, Refusal};

/// The most each text may have. Keywords count bytes.
const LIMITS: [(&str, usize); 6] = [
    ("name", 30),
    ("subtitle", 30),
    ("promotionalText", 170),
    ("keywords", 100),
    ("description", 4000),
    ("whatsNew", 4000),
];
pub(crate) const SLOTS: [(&str, u32, u32); 3] = [
    ("IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE", 1290, 2796),
    ("IPAD_13_PROFILE", 2064, 2752),
    ("MAC_PROFILE", 1280, 800),
];

/// Apple's list of slots and sizes, in small.
pub(crate) fn reference() -> Value {
    let ids = |kind: &str| {
        SLOTS.map(|s| json!({ "placementGroupId": s.0, "specs": [format!("{kind}-{}", s.0)] })).to_vec()
    };
    let types = [("APP_SCREENSHOT", "i"), ("APP_PREVIEW", "v")].map(|(id, kind)| {
        json!({ "placementTypeId": id, "acceptsAssetCategories": ["APP_SCREENSHOTS_AND_PREVIEWS"],
            "specMappings": ids(kind) })
    });
    let specs = |kind: &str| {
        let one = |(slot, w, h): (&str, u32, u32)| {
            json!({ "specId": format!("{kind}-{slot}"),
                "dimensions": { "minWidth": w, "maxWidth": w, "minHeight": h, "maxHeight": h } })
        };
        SLOTS.map(one).to_vec()
    };
    json!({ "links": { "self": "x" }, "data": [{ "type": "appAssetLibraryRefData", "id": "all", "attributes": {
        "placementTypes": types, "imageSpecs": specs("i"), "videoSpecs": specs("v") } }] })
}

pub(super) fn no<T>(code: &'static str, detail: impl Into<String>) -> Result<T, Refusal> {
    Err((409, code, detail.into()))
}

pub(crate) fn open(state: &str) -> bool {
    ["PREPARE_FOR_SUBMISSION", "REJECTED", "METADATA_REJECTED", "DEVELOPER_REJECTED"].contains(&state)
}

impl Fake {
    /// Apple works on what it was sent: each look brings it nearer.
    pub fn work(&self) {
        for t in &mut self.store.borrow_mut().things {
            let left = t.links.get("left").and_then(Value::as_u64).unwrap_or(0);
            if t.text("state") != "UPLOAD_COMPLETE" {
                continue;
            }
            if left > 0 {
                t.links.insert("left".to_owned(), json!(left - 1));
            } else {
                t.attributes.insert("state".to_owned(), json!("PREPARE_FOR_SUBMISSION"));
            }
        }
    }

    /// Does a write of the API, or refuses it.
    pub fn change(&self, method: &str, parts: &[&str], body: &Value) -> Result<(u16, Value), Refusal> {
        let mut store = self.store.borrow_mut();
        let data = &body["data"];
        let mut said = data["attributes"].as_object().cloned().unwrap_or_default();
        let related = data["relationships"].as_object().cloned().unwrap_or_default();
        let links: Map<String, Value> = related.into_iter().map(|(n, l)| (n, l["data"].clone())).collect();
        if let Some((from, into)) = self.mangle {
            for text in said.values_mut().filter(|v| v.is_string()) {
                *text = json!(text.as_str().unwrap().replace(from, into));
            }
        }
        match (method, parts) {
            ("POST", ["betaGroups", id, "relationships", "builds"]) => {
                let group = store.find("betaGroups", id).unwrap();
                let list = group.links.entry("builds").or_insert_with(|| json!([])).as_array_mut().unwrap();
                list.extend(data.as_array().unwrap().iter().cloned());
                Ok((204, Value::Null))
            }
            ("POST", ["appPriceSchedules"]) => self.schedule(&mut store, body),
            ("POST", ["appAvailabilities"]) => self.offer(&mut store, body),
            ("POST", [kind]) => {
                let id = self.create(&mut store, kind, said, links)?;
                let made = store.find(kind, &id).unwrap();
                made.unseen = self.lag;
                Ok((201, json!({ "data": made.show(""), "links": { "self": "x" } })))
            }
            ("PATCH", [kind, id]) => {
                self.update(&mut store, kind, id, said, links)?;
                Ok((200, json!({ "data": store.find(kind, id).unwrap().show(""), "links": { "self": "x" } })))
            }
            ("DELETE", [kind, id]) => {
                let old = store.find(kind, id).unwrap().clone();
                editable(&store, &old)?;
                store.things.retain(|t| t.id != *id);
                Ok((204, Value::Null))
            }
            _ => Err((404, "NOT_FOUND", parts.join("/"))),
        }
    }

    fn create(
        &self,
        store: &mut Store,
        kind: &str,
        mut said: Map<String, Value>,
        links: Map<String, Value>,
    ) -> Result<String, Refusal> {
        let new = Thing {
            kind: kind.to_owned(),
            id: String::new(),
            app: String::new(),
            attributes: said.clone(),
            links: links.clone(),
            unseen: 0,
        };
        editable(store, &new)?;
        let parent = links.values().find_map(|l| {
            let id = l["id"].as_str()?;
            store.things.iter().find(|t| t.id == id).map(|t| t.app.clone())
        });
        let app = parent.unwrap_or_default();
        texts(store, &new)?;
        match kind {
            "appStoreVersions" => return version(store, &app, said, links),
            "appStoreVersionLocalizations" | "appInfoLocalizations" => {
                let back = if kind == "appInfoLocalizations" { "appInfo" } else { "appStoreVersion" };
                let taken = store
                    .all(kind)
                    .any(|t| t.linked(back) == new.linked(back) && t.text("locale") == new.text("locale"));
                if taken {
                    return no("ENTITY_ERROR.ATTRIBUTE.INVALID.DUPLICATE", "locale");
                }
            }
            "appStoreVersionPhasedReleases" | "appStoreReviewDetails" => {
                if store.all(kind).any(|t| t.linked("appStoreVersion") == new.linked("appStoreVersion")) {
                    return no("ENTITY_ERROR.RELATIONSHIP.INVALID", "there is one already");
                }
            }
            "appAssetLibraryImages" | "appAssetLibraryVideos" => {
                said.insert("state".to_owned(), json!("AWAITING_UPLOAD"));
                let id = store.add(&app, kind, Value::Object(said.clone()), Value::Object(links));
                let size = said["fileSize"].as_u64().unwrap();
                let half = size / 2;
                let part = |offset: u64, length: u64| {
                    json!({ "method": "PUT", "url": format!("https://files.example.com/signed/{id}"), "offset": offset,
                        "length": length, "requestHeaders": [{ "name": "Content-Type", "value": "image/png" }] })
                };
                let parts = json!([part(0, half), part(half, size - half)]);
                store.find(kind, &id).unwrap().attributes.insert("uploadOperations".to_owned(), parts);
                return Ok(id);
            }
            "buildUploads" | "buildUploadFiles" => return self.begin(store, &app, &new, links),
            "appAssetLibraryPlacements" => placement(store, &new, &mut said)?,
            "appAssetLibraryPlacementOrderingRequests" => return order(store, &app, &new, links),
            "reviewSubmissions" => {
                if store.all(kind).any(|t| {
                    t.app == app
                        && t.text("platform") == new.text("platform")
                        && t.text("state") != "COMPLETE"
                }) {
                    return no("STATE_ERROR", "there is an open submission");
                }
                said.insert("state".to_owned(), json!("READY_FOR_REVIEW"));
            }
            "reviewSubmissionItems" => {
                let id = new.linked("appStoreVersion").to_owned();
                if store.find("appStoreVersions", &id).unwrap().linked("build").is_empty() {
                    return no("STATE_ERROR.ENTITY_STATE_INVALID", "the version has no build");
                }
                follow(store, &id, "READY_FOR_REVIEW");
                said.insert("state".to_owned(), json!("READY_FOR_REVIEW"));
            }
            _ => return Err((404, "NOT_FOUND", kind.to_owned())),
        }
        Ok(store.add(&app, kind, Value::Object(said), Value::Object(links)))
    }

    fn update(
        &self,
        store: &mut Store,
        kind: &str,
        id: &str,
        mut said: Map<String, Value>,
        links: Map<String, Value>,
    ) -> Result<(), Refusal> {
        let old = store.find(kind, id).unwrap().clone();
        editable(store, &old)?;
        texts(store, &Thing { attributes: said.clone(), ..old.clone() })?;
        if kind == "buildUploadFiles" {
            return self.arrived(store, id);
        }
        if said.remove("uploaded") == Some(json!(true)) {
            let got: u64 = self.parts.borrow().iter().filter(|p| p.0 == id).map(|p| p.2).sum();
            let size = old.attributes["fileSize"].as_u64().unwrap();
            // A part sent twice counts once; the tests never send half of one.
            if got < size {
                return no("ENTITY_ERROR.ATTRIBUTE.INVALID", "the bytes received don't match fileSize");
            }
            said.insert("state".to_owned(), json!("UPLOAD_COMPLETE"));
            store.find(kind, id).unwrap().attributes.remove("uploadOperations");
            store.find(kind, id).unwrap().links.insert("left".to_owned(), json!(self.slow));
        }
        if kind == "builds" && old.attributes["usesNonExemptEncryption"].is_boolean() {
            return no("ENTITY_ERROR.ATTRIBUTE.INVALID", "already set");
        }
        if kind == "reviewSubmissions" && said.remove("submitted") == Some(json!(true)) {
            said.insert("state".to_owned(), json!("WAITING_FOR_REVIEW"));
            for item in store.under(id, "items") {
                follow(store, item.linked("appStoreVersion"), "WAITING_FOR_REVIEW");
            }
        }
        let thing = store.find(kind, id).unwrap();
        thing.attributes.extend(said);
        thing.links.extend(links);
        Ok(())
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

/// Only what belongs to a version that is being prepared can change.
fn editable(store: &Store, thing: &Thing) -> Result<(), Refusal> {
    let mut at = thing.clone();
    loop {
        let state = match at.kind.as_str() {
            "appStoreVersions" if !at.id.is_empty() => at.text("appVersionState"),
            "appInfos" => at.text("state"),
            _ => "PREPARE_FOR_SUBMISSION",
        };
        if !open(state) {
            return no("STATE_ERROR.INVALID_STATE", format!("not permitted in {state}"));
        }
        // A review submission is about a version, not part of it.
        let up = ["appStoreVersionLocalization", "appStoreVersion", "appInfo"]
            .iter()
            .find(|n| !at.linked(n).is_empty());
        let next = up.and_then(|n| store.things.iter().find(|t| t.id == at.linked(n)));
        match next {
            Some(t) => at = t.clone(),
            None => return Ok(()),
        }
    }
}

fn texts(store: &Store, thing: &Thing) -> Result<(), Refusal> {
    for (name, most) in LIMITS {
        let text = thing.text(name);
        let long = if name == "keywords" { text.len() } else { text.chars().count() };
        if long > most {
            return no("ENTITY_ERROR.ATTRIBUTE.INVALID.TOO_LONG", name);
        }
    }
    if !thing.text("whatsNew").is_empty() {
        let ours = store.all("appStoreVersions").find(|v| v.id == thing.linked("appStoreVersion"));
        let first =
            ours.is_some_and(|v| store.all("appStoreVersions").filter(|o| o.app == v.app).count() == 1);
        if first {
            return no("STATE_ERROR", "whatsNew cannot be edited at this time");
        }
    }
    Ok(())
}

/// A new version brings copies of the last one's texts, and app details that can be changed.
fn version(
    store: &mut Store,
    app: &str,
    mut said: Map<String, Value>,
    links: Map<String, Value>,
) -> Result<String, Refusal> {
    let last = store
        .all("appStoreVersions")
        .filter(|v| v.app == app && Some(v.text("platform")) == said["platform"].as_str());
    let last: Vec<Thing> = last.cloned().collect();
    if last.iter().any(|v| {
        !["READY_FOR_DISTRIBUTION", "REPLACED_WITH_NEW_VERSION"].contains(&v.text("appVersionState"))
            || said["versionString"] == v.text("versionString")
    }) {
        return no(
            "ENTITY_ERROR.RELATIONSHIP.INVALID",
            "You cannot create a new version of the App in the current state.",
        );
    }
    said.insert("appVersionState".to_owned(), json!("PREPARE_FOR_SUBMISSION"));
    said.insert("createdDate".to_owned(), json!("2026-12-27T00:00:00-08:00"));
    let id = store.add(app, "appStoreVersions", Value::Object(said), Value::Object(links));
    let copy = |store: &mut Store, from: &str, name: &str, back: &str, parent: Value| {
        for child in store.under(from, name) {
            let mut attributes = child.attributes.clone();
            attributes.remove("whatsNew");
            let links = json!({ back: parent.clone() });
            store.add(app, &child.kind, Value::Object(attributes), links);
        }
    };
    if let Some(last) = last.last() {
        copy(store, &last.id, "appStoreVersionLocalizations", "appStoreVersion", to("appStoreVersions", &id));
    }
    let info = store.all("appInfos").filter(|i| i.app == app).last().cloned();
    if let Some(live) = info.filter(|i| !open(i.text("state"))) {
        let new = store.add(
            app,
            "appInfos",
            json!({ "state": "PREPARE_FOR_SUBMISSION" }),
            Value::Object(live.links.clone()),
        );
        for name in ["appInfoLocalizations", "ageRatingDeclaration"] {
            copy(store, &live.id, name, "appInfo", to("appInfos", &new));
        }
    }
    Ok(id)
}

fn placement(store: &Store, new: &Thing, said: &mut Map<String, Value>) -> Result<(), Refusal> {
    let kind = if new.links.contains_key("image") { "image" } else { "video" };
    let asset = store.things.iter().find(|t| t.id == new.linked(kind)).unwrap();
    if asset.text("state") != "PREPARE_FOR_SUBMISSION" {
        return no("STATE_ERROR.INVALID_ASSET_STATE", "the asset isn't ready");
    }
    if !SLOTS.iter().any(|s| s.0 == new.text("placementGroup")) {
        return no("ENTITY_ERROR.ATTRIBUTE.INVALID", "placementGroup");
    }
    let slot = |t: &&Thing| {
        t.linked("appStoreVersionLocalization") == new.linked("appStoreVersionLocalization")
            && ["placementType", "placementGroup"].iter().all(|n| t.text(n) == new.text(n))
    };
    let most = if kind == "image" { 10 } else { 3 };
    if store.all("appAssetLibraryPlacements").filter(slot).count() >= most {
        return no("STATE_ERROR", format!("{most} is the most"));
    }
    said.insert("mediaType".to_owned(), json!(kind.to_uppercase()));
    said.insert("state".to_owned(), json!("PARENT_PREPARE_FOR_SUBMISSION"));
    Ok(())
}

fn order(store: &mut Store, app: &str, new: &Thing, links: Map<String, Value>) -> Result<String, Refusal> {
    let ids: Vec<String> = links["orderedPlacements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap().to_owned())
        .collect();
    for id in &ids {
        let at = store.things.iter().position(|t| t.id == *id).unwrap();
        if store.things[at].text("placementGroup") != new.text("placementGroup") {
            return no("ENTITY_ERROR.RELATIONSHIP.INVALID", "another group");
        }
        let thing = store.things.remove(at);
        store.things.push(thing);
    }
    Ok(store.add(
        app,
        "appAssetLibraryPlacementOrderingRequests",
        json!({}),
        json!({ "orderedPlacements": links["orderedPlacements"] }),
    ))
}
