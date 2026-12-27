//! What the practice copy keeps: Apple's things, whose app each belongs to, and what a new account holds.

use serde_json::{Map, Value, json};

/// One thing, with links to what it belongs to.
#[derive(Clone, Debug)]
pub struct Thing {
    /// Apple's word for its type.
    pub kind: String,
    /// Its id.
    pub id: String,
    /// The app it is under.
    pub app: String,
    /// What it says.
    pub attributes: Map<String, Value>,
    /// What it belongs to.
    pub links: Map<String, Value>,
    /// Lists leave it out this many times, as when one of Apple's machines hasn't heard of it yet.
    pub unseen: u32,
}

/// Under which name a list of children is read, their type, and the link that leads back.
const CHILDREN: &[(&str, &str, &str)] = &[
    ("appInfos", "appInfos", "app"),
    ("appStoreVersions", "appStoreVersions", "app"),
    ("betaGroups", "betaGroups", "app"),
    ("assetLibrary", "appAssetLibraries", "app"),
    ("appInfoLocalizations", "appInfoLocalizations", "appInfo"),
    ("ageRatingDeclaration", "ageRatingDeclarations", "appInfo"),
    ("appStoreVersionLocalizations", "appStoreVersionLocalizations", "appStoreVersion"),
    ("appStoreReviewDetail", "appStoreReviewDetails", "appStoreVersion"),
    ("appStoreVersionPhasedRelease", "appStoreVersionPhasedReleases", "appStoreVersion"),
    ("placements", "appAssetLibraryPlacements", "appStoreVersionLocalization"),
    ("images", "appAssetLibraryImages", "assetLibrary"),
    ("videos", "appAssetLibraryVideos", "assetLibrary"),
    ("buildUploads", "buildUploads", "app"),
    ("buildUploadFiles", "buildUploadFiles", "buildUpload"),
    ("appPriceSchedule", "appPriceSchedules", "app"),
    ("appPricePoints", "appPricePoints", "app"),
    ("manualPrices", "appPrices", "appPriceSchedule"),
    ("appAvailabilityV2", "appAvailabilities", "app"),
    ("territoryAvailabilities", "territoryAvailabilities", "appAvailability"),
    ("reviewSubmissions", "reviewSubmissions", "app"),
    ("items", "reviewSubmissionItems", "reviewSubmission"),
];

/// Everything there is.
#[derive(Clone, Debug, Default)]
pub struct Store {
    /// In the order they were made.
    pub things: Vec<Thing>,
    count: u32,
}

impl Store {
    /// Adds a thing and returns its id.
    pub fn add(&mut self, app: &str, kind: &str, attributes: Value, links: Value) -> String {
        self.count += 1;
        let id = if kind == "apps" { app.to_owned() } else { format!("{kind}-{}", self.count) };
        self.things.push(Thing {
            kind: kind.to_owned(),
            id: id.clone(),
            app: app.to_owned(),
            attributes: attributes.as_object().cloned().unwrap_or_default(),
            links: links.as_object().cloned().unwrap_or_default(),
            unseen: 0,
        });
        id
    }

    /// Something of everybody's, with an id of its own.
    pub fn name(&mut self, id: &str, kind: &str, attributes: Value) {
        self.add("", kind, attributes, Value::Null);
        self.things.last_mut().unwrap().id = id.to_owned();
    }

    /// One thing.
    pub fn find(&mut self, kind: &str, id: &str) -> Option<&mut Thing> {
        self.things.iter_mut().find(|t| t.kind == kind && t.id == id)
    }

    /// All of a type.
    pub fn all(&self, kind: &str) -> impl Iterator<Item = &Thing> {
        self.things.iter().filter(move |t| t.kind == kind)
    }

    /// The type and the link back of a list, by the name in its address.
    pub fn child(name: &str) -> Option<(&'static str, &'static str)> {
        CHILDREN.iter().find(|c| c.0 == name).map(|c| (c.1, c.2))
    }

    /// The children of a thing, by the name in the list's address.
    pub fn under(&self, parent: &str, name: &str) -> Vec<Thing> {
        let Some((kind, back)) = Store::child(name) else { return Vec::new() };
        self.all(kind).filter(|t| t.linked(back) == parent).cloned().collect()
    }
}

impl Thing {
    /// A text it says, or nothing.
    pub fn text(&self, name: &str) -> &str {
        self.attributes.get(name).and_then(Value::as_str).unwrap_or("")
    }

    /// The id of what it is linked to, or nothing.
    pub fn linked(&self, name: &str) -> &str {
        self.links.get(name).and_then(|l| l["id"].as_str()).unwrap_or("")
    }

    /// As Apple shows it: the data of a link only when it was asked for.
    pub fn show(&self, include: &str) -> Value {
        let mut out = json!({ "type": self.kind, "id": self.id });
        if !self.attributes.is_empty() {
            out["attributes"] = Value::Object(self.attributes.clone());
        }
        let asked = |name: &str| include.split(',').any(|i| i == name);
        let links = self.links.iter().filter(|(name, _)| asked(name));
        let links: Map<String, Value> = links.map(|(n, l)| (n.clone(), json!({ "data": l }))).collect();
        if !links.is_empty() {
            out["relationships"] = Value::Object(links);
        }
        out
    }
}

/// A link.
pub fn to(kind: &str, id: &str) -> Value {
    json!({ "type": kind, "id": id })
}

/// The app of the brief.
pub const OURS: &str = "1001";
/// The app beside it, that nobody may touch.
pub const NEIGHBOUR: &str = "1002";

/// An account with two apps, each with a released version 1.0 in English and German.
pub fn account() -> Store {
    let mut s = Store::default();
    // The neighbour comes first, and its bundle ID begins like ours, which Apple's filter finds too.
    for (app, bundle) in [(NEIGHBOUR, "com.example.notes.pro"), (OURS, "com.example.notes")] {
        s.add(
            app,
            "apps",
            json!({ "bundleId": bundle, "name": "Notes", "primaryLocale": "en-US", "sku": bundle,
                "contentRightsDeclaration": "DOES_NOT_USE_THIRD_PARTY_CONTENT" }),
            json!({}),
        );
        super::shop::stock(&mut s, app);
        let app_link = json!({ "app": to("apps", app) });
        s.add(app, "appAssetLibraries", json!({}), app_link.clone());
        let group = json!({ "name": "Friends", "isInternalGroup": true, "hasAccessToAllBuilds": false });
        s.add(app, "betaGroups", group, app_link.clone());
        let version = s.add(
            app,
            "appStoreVersions",
            json!({
                "platform": "IOS", "versionString": "1.0", "appVersionState": "READY_FOR_DISTRIBUTION",
                "copyright": "2025 Example Ltd", "releaseType": "AFTER_APPROVAL", "earliestReleaseDate": null,
                "createdDate": "2025-05-01T00:00:00-07:00"
            }),
            app_link.clone(),
        );
        let info = s.add(app, "appInfos", json!({ "state": "READY_FOR_DISTRIBUTION" }), {
            json!({ "app": to("apps", app), "primaryCategory": to("appCategories", "UTILITIES") })
        });
        s.add(
            app,
            "ageRatingDeclarations",
            json!({ "gambling": false }),
            json!({ "appInfo": to("appInfos", &info) }),
        );
        for (locale, text) in [("en-US", "Old words."), ("de-DE", "Alte Worte.")] {
            let words = json!({ "locale": locale, "description": text, "keywords": "old", "whatsNew": null,
                "promotionalText": null, "supportUrl": "https://example.com/help", "marketingUrl": null });
            let of = json!({ "appStoreVersion": to("appStoreVersions", &version) });
            s.add(app, "appStoreVersionLocalizations", words, of);
            let name =
                json!({ "locale": locale, "name": "Notes", "subtitle": null, "privacyPolicyUrl": null });
            s.add(app, "appInfoLocalizations", name, json!({ "appInfo": to("appInfos", &info) }));
        }
    }
    s
}
