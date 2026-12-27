//! The app's record: a new one, its texts and pictures.

use app_store::picture;
use serde_json::{Map, Value, json};

use super::{Query, Refused, Site, known, refuse, text};
use crate::api::rules::{SLOTS, open};
use crate::api::shop::points;
use crate::api::store::to;

/// Registered with Apple and not used by any app yet.
pub(super) const BUNDLES: [&str; 2] = ["com.example.tasks", "com.example.timer"];
/// Names that another developer has.
const TAKEN: [&str; 2] = ["calendar", "timer"];
pub(super) const PLATFORMS: [(&str, &str); 4] =
    [("IOS", "iOS"), ("MAC_OS", "macOS"), ("TV_OS", "tvOS"), ("VISION_OS", "visionOS")];
pub(super) const CATEGORIES: [&str; 8] =
    ["BUSINESS", "EDUCATION", "FINANCE", "GAMES", "LIFESTYLE", "PRODUCTIVITY", "REFERENCE", "UTILITIES"];
pub(super) const PEOPLE: [&str; 3] = ["Ada Example", "Ben Example", "Cleo Example"];
/// What each kind of text may be changed to from the pages.
const TEXTS: [(&str, &[&str]); 5] = [
    (
        "appStoreReviewDetails",
        &["contactFirstName", "contactLastName", "contactPhone", "contactEmail", "notes"],
    ),
    ("apps", &["contentRightsDeclaration"]),
    ("appInfoLocalizations", &["name", "subtitle", "privacyPolicyUrl"]),
    ("appStoreVersions", &["copyright"]),
    (
        "appStoreVersionLocalizations",
        &["description", "keywords", "promotionalText", "whatsNew", "supportUrl", "marketingUrl"],
    ),
];

impl Site {
    /// Makes an app. Every mistake is said at once, each at its field.
    pub(super) fn new_app(&self, said: &Value) -> Result<Value, Refused> {
        self.signed()?;
        let mut wrong: Refused = Vec::new();
        let mut no = |field: &str, text: &str| wrong.push((field.to_owned(), text.to_owned()));
        let list = |name: &str| -> Vec<&str> {
            said[name].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
        };
        let platforms = list("platforms");
        if platforms.is_empty() || platforms.iter().any(|p| !PLATFORMS.iter().any(|q| q.0 == *p)) {
            no("platforms", "Choose at least one platform");
        }
        let (name, language, bundle, sku) =
            (text(said, "name"), text(said, "language"), text(said, "bundle"), text(said, "sku"));
        let mut store = self.apple.store.borrow_mut();
        if name.is_empty() {
            no("name", "Enter a name");
        } else if name.chars().count() > 30 {
            no("name", "A name can have 30 characters at most");
        } else if TAKEN.contains(&name.to_lowercase().as_str()) {
            no("name", "Another developer uses this name. Choose another one");
        } else if store.all("appInfoLocalizations").any(|t| t.text("name").eq_ignore_ascii_case(name)) {
            no("name", "Another app in your account uses this name. Choose another one");
        }
        if language.is_empty() {
            no("language", "Choose the primary language");
        }
        if !BUNDLES.contains(&bundle) || store.all("apps").any(|a| a.text("bundleId") == bundle) {
            no("bundle", "Choose a bundle ID");
        }
        if sku.is_empty() {
            no("sku", "Enter a SKU");
        } else if !sku.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)) {
            no("sku", "A SKU can have letters, digits, hyphens, periods and underscores");
        } else if store.all("apps").any(|a| a.text("sku") == sku) {
            no("sku", "Another app in your account uses this SKU");
        }
        match text(said, "access") {
            "full" => {}
            "limited" if list("people").is_empty() => no("access", "Choose who may see this app"),
            "limited" => {}
            _ => no("access", "Choose limited or full access"),
        }
        if !wrong.is_empty() {
            return Err(wrong);
        }
        let app = (1001 + store.all("apps").count()).to_string();
        let about = json!({ "bundleId": bundle, "name": name, "primaryLocale": language, "sku": sku,
            "contentRightsDeclaration": null });
        store.add(&app, "apps", about, json!({}));
        points(&mut store, &app);
        let of = json!({ "app": to("apps", &app) });
        store.add(&app, "appAssetLibraries", json!({}), of.clone());
        let info = store.add(&app, "appInfos", json!({ "state": "PREPARE_FOR_SUBMISSION" }), of.clone());
        let of_info = json!({ "appInfo": to("appInfos", &info) });
        store.add(&app, "ageRatingDeclarations", json!({}), of_info.clone());
        let words = json!({ "locale": language, "name": name, "subtitle": null, "privacyPolicyUrl": null });
        store.add(&app, "appInfoLocalizations", words, of_info);
        for platform in platforms {
            let about = json!({ "platform": platform, "versionString": "1.0", "copyright": null,
                "appVersionState": "PREPARE_FOR_SUBMISSION", "releaseType": "AFTER_APPROVAL",
                "earliestReleaseDate": null, "createdDate": "2026-12-27T00:00:00-08:00" });
            let version = store.add(&app, "appStoreVersions", about, of.clone());
            let words = json!({ "locale": language, "description": null, "keywords": null, "whatsNew": null,
                "promotionalText": null, "supportUrl": null, "marketingUrl": null });
            let of = json!({ "appStoreVersion": to("appStoreVersions", &version) });
            store.add(&app, "appStoreVersionLocalizations", words, of);
        }
        Ok(json!({ "id": app }))
    }

    /// Saves fields of one page: all of them or none.
    pub(super) fn texts(&self, said: &Value) -> Result<Value, Refused> {
        let all: Vec<&Value> = said["changes"].as_array().into_iter().flatten().collect();
        let before = self.apple.store.borrow().things.clone();
        let mut wrong = Vec::new();
        for change in all {
            let (kind, id) = (text(change, "kind"), text(change, "id"));
            let Some((_, may)) = TEXTS.iter().find(|t| t.0 == kind) else {
                return refuse("", "This can't be changed here");
            };
            let new = kind == "appStoreReviewDetails" && id.is_empty();
            if !new {
                known(&mut self.apple.store.borrow_mut(), kind, id)?;
            }
            let values = change["values"].as_object().cloned().unwrap_or_default();
            for (field, value) in &values {
                let value = value.as_str().unwrap_or("");
                if !may.contains(&field.as_str()) {
                    wrong.push((field.clone(), "This can't be changed here".to_owned()));
                } else if field == "name" && value.is_empty() {
                    wrong.push((field.clone(), "Enter a name".to_owned()));
                } else if field.ends_with("Url") && !value.is_empty() && !address(value) {
                    wrong.push((field.clone(), "Enter a whole address, with https://".to_owned()));
                }
            }
            // An emptied field is no text at all.
            let values: Map<String, Value> =
                values.into_iter().map(|(n, v)| (n, if v == "" { Value::Null } else { v })).collect();
            let done = if new {
                let version = text(change, "version");
                known(&mut self.apple.store.borrow_mut(), "appStoreVersions", version)?;
                let version = to("appStoreVersions", version);
                let of = json!({ "appStoreVersion": { "data": version } });
                self.api("POST", &[kind], json!({ "attributes": values, "relationships": of }))
            } else {
                self.api("PATCH", &[kind, id], json!({ "attributes": values }))
            };
            if let Err(why) = done {
                wrong.extend(why);
            }
        }
        if wrong.is_empty() {
            return Ok(json!({}));
        }
        self.apple.store.borrow_mut().things = before;
        Err(wrong)
    }

    pub(super) fn category(&self, said: &Value) -> Result<Value, Refused> {
        let (info, category) = (text(said, "info"), text(said, "category"));
        known(&mut self.apple.store.borrow_mut(), "appInfos", info)?;
        if !CATEGORIES.contains(&category) {
            return refuse("category", "Choose a category");
        }
        let links = json!({ "primaryCategory": { "data": to("appCategories", category) } });
        self.api("PATCH", &["appInfos", info], json!({ "relationships": links }))
    }

    /// Takes a file a page sends: a screenshot, a document, or something for App Review.
    pub(super) fn file(&self, what: &str, ask: &Query<'_>, bytes: &[u8]) -> Result<Value, Refused> {
        let name = ask.of("name");
        if bytes.is_empty() || name.is_empty() {
            return refuse("file", format!("{name} is empty"));
        }
        match what {
            "picture" => self.picture(ask, name, bytes),
            "document" => self.document(ask.of("build"), name),
            "attachment" => self.attachment(ask.of("submission"), name),
            _ => refuse("", "There is no such place for a file"),
        }
    }

    fn picture(&self, ask: &Query<'_>, name: &str, bytes: &[u8]) -> Result<Value, Refused> {
        let mut store = self.apple.store.borrow_mut();
        let words = known(&mut store, "appStoreVersionLocalizations", ask.of("language"))?;
        let version = known(&mut store, "appStoreVersions", words.linked("appStoreVersion"))?;
        if !open(version.text("appVersionState")) {
            return refuse("file", "Screenshots can't be changed in this status");
        }
        let Some((slot, width, height)) = SLOTS.iter().find(|s| s.0 == ask.of("slot")) else {
            return refuse("file", "There is no such size");
        };
        let Some(is) = picture::read(bytes) else {
            return refuse("file", format!("{name}: only PNG and JPEG files"));
        };
        if ![(*width, *height), (*height, *width)].contains(&(is.width, is.height)) {
            return refuse(
                "file",
                format!("{name}: the dimensions are wrong. It should be {width} × {height} pixels"),
            );
        }
        if is.alpha {
            return refuse("file", format!("{name}: images can't have alpha channels or transparencies"));
        }
        let taken = store.all("appAssetLibraryPlacements").filter(|p| {
            p.linked("appStoreVersionLocalization") == words.id && p.text("placementGroup") == *slot
        });
        if taken.count() >= 10 {
            return refuse("file", format!("{name}: 10 screenshots at most"));
        }
        let library = store.all("appAssetLibraries").find(|l| l.app == words.app).unwrap().id.clone();
        let about = json!({ "fileName": name, "referenceName": name, "fileSize": bytes.len(),
            "state": "PREPARE_FOR_SUBMISSION" });
        let of = json!({ "assetLibrary": to("appAssetLibraries", &library) });
        let image = store.add(&words.app, "appAssetLibraryImages", about, of);
        let about = json!({ "placementType": "APP_SCREENSHOT", "placementGroup": slot, "mediaType": "IMAGE",
            "state": "PARENT_PREPARE_FOR_SUBMISSION" });
        let links = json!({ "image": to("appAssetLibraryImages", &image),
            "appStoreVersionLocalization": to("appStoreVersionLocalizations", &words.id) });
        Ok(json!({ "id": store.add(&words.app, "appAssetLibraryPlacements", about, links) }))
    }

    pub(super) fn remove_picture(&self, said: &Value) -> Result<Value, Refused> {
        let id = text(said, "id");
        known(&mut self.apple.store.borrow_mut(), "appAssetLibraryPlacements", id)?;
        self.api("DELETE", &["appAssetLibraryPlacements", id], Value::Null)
    }
}

pub(super) fn address(text: &str) -> bool {
    let host = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://")).unwrap_or("");
    host.contains('.') && !text.contains(' ')
}
