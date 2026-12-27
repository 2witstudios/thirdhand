//! The declarations: privacy, age and encryption. They are legal statements, so nothing is taken half answered.

use app_store::check::AGE;
use app_store::lists::OFTEN;
use serde_json::{Map, Value, json};

use super::{Refused, Site, known, note, refuse, text};
use crate::api::rules::open;
use crate::api::store::{Store, Thing};

/// Kinds of data, as Apple groups them.
pub(super) const DATA: [(&str, &[&str]); 16] = [
    (
        "Contact Info",
        &["Name", "Email Address", "Phone Number", "Physical Address", "Other User Contact Info"],
    ),
    ("Health & Fitness", &["Health", "Fitness"]),
    ("Financial Info", &["Payment Info", "Credit Info", "Other Financial Info"]),
    ("Location", &["Precise Location", "Coarse Location"]),
    ("Sensitive Info", &["Sensitive Info"]),
    ("Contacts", &["Contacts"]),
    (
        "User Content",
        &[
            "Emails or Text Messages",
            "Photos or Videos",
            "Audio Data",
            "Gameplay Content",
            "Customer Support",
            "Other User Content",
        ],
    ),
    ("Browsing History", &["Browsing History"]),
    ("Search History", &["Search History"]),
    ("Identifiers", &["User ID", "Device ID"]),
    ("Purchases", &["Purchase History"]),
    ("Usage Data", &["Product Interaction", "Advertising Data", "Other Usage Data"]),
    ("Diagnostics", &["Crash Data", "Performance Data", "Other Diagnostic Data"]),
    ("Surroundings", &["Environment Scanning"]),
    ("Body", &["Hands", "Head"]),
    ("Other Data", &["Other Data Types"]),
];
pub(super) const PURPOSES: [&str; 6] = [
    "Third-Party Advertising",
    "Developer’s Advertising or Marketing",
    "Analytics",
    "Product Personalization",
    "App Functionality",
    "Other Purposes",
];
/// What the encryption dialog asks first. Only the last needs nothing more.
pub(super) const ENCRYPTION: [(&str, &str); 4] = [
    ("own", "Encryption algorithms that are proprietary or not accepted as standard"),
    ("standard", "Standard encryption algorithms instead of, or in addition to, Apple's own"),
    ("both", "Both algorithms mentioned above"),
    ("none", "None of the algorithms mentioned above"),
];

/// The privacy answers of an app: `collects`, `types` with each one's answers, and what was `published`.
pub(super) fn privacy(store: &mut Store, app: &str) -> Thing {
    if let Some(there) = store.all("practicePrivacy").find(|p| p.app == app) {
        return there.clone();
    }
    // An app that is on the store has answered.
    let old = store
        .all("appStoreVersions")
        .any(|v| v.app == app && v.text("appVersionState").starts_with("READY_FOR_D"));
    let collects = if old { json!(false) } else { Value::Null };
    let published = if old { json!({ "collects": false, "types": {} }) } else { Value::Null };
    let about = json!({ "collects": collects, "types": {}, "published": published });
    let id = note(store, app, "practicePrivacy", about);
    store.find("practicePrivacy", &id).unwrap().clone()
}

impl Site {
    fn set_privacy(&self, app: &str, values: Value) -> Result<Value, Refused> {
        let mut store = self.apple.store.borrow_mut();
        let id = privacy(&mut store, app).id;
        let there = store.find("practicePrivacy", &id).unwrap();
        there.attributes.extend(values.as_object().unwrap().clone());
        Ok(json!({}))
    }

    fn privacy_of(&self, said: &Value) -> Result<Thing, Refused> {
        let mut store = self.apple.store.borrow_mut();
        let app = known(&mut store, "apps", text(said, "app"))?;
        Ok(privacy(&mut store, &app.id))
    }

    pub(super) fn collects(&self, said: &Value) -> Result<Value, Refused> {
        let now = self.privacy_of(said)?;
        match said["collects"].as_bool() {
            Some(false) => self.set_privacy(&now.app, json!({ "collects": false, "types": {} })),
            // It counts only when the kinds of data are saved.
            Some(true) => Ok(json!({ "next": "types" })),
            None => refuse("collects", "Choose an answer"),
        }
    }

    pub(super) fn types(&self, said: &Value) -> Result<Value, Refused> {
        let now = self.privacy_of(said)?;
        let chosen: Vec<&str> =
            said["types"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if chosen.is_empty() || chosen.iter().any(|t| !DATA.iter().any(|d| d.1.contains(t))) {
            return refuse("types", "Choose at least one type of data");
        }
        let old = &now.attributes["types"];
        let types: Map<String, Value> = chosen.iter().map(|t| ((*t).to_owned(), old[*t].clone())).collect();
        self.set_privacy(&now.app, json!({ "collects": true, "types": types }))
    }

    pub(super) fn one_type(&self, said: &Value) -> Result<Value, Refused> {
        let now = self.privacy_of(said)?;
        let (kind, mut types) = (text(said, "type"), now.attributes["types"].clone());
        if types.get(kind).is_none() {
            return refuse("type", "This type of data isn't chosen");
        }
        let uses: Vec<&str> =
            said["purposes"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if uses.is_empty() || uses.iter().any(|u| !PURPOSES.contains(u)) {
            return refuse("purposes", "Choose at least one purpose");
        }
        for (field, ask) in [("linked", "linked to the user's identity"), ("tracking", "used for tracking")] {
            if !said[field].is_boolean() {
                return refuse(field, format!("Say whether {kind} is {ask}"));
            }
        }
        types[kind] = json!({ "purposes": uses, "linked": said["linked"], "tracking": said["tracking"] });
        self.set_privacy(&now.app, json!({ "types": types }))
    }

    pub(super) fn publish(&self, said: &Value) -> Result<Value, Refused> {
        let now = self.privacy_of(said)?;
        let (collects, types) = (&now.attributes["collects"], &now.attributes["types"]);
        if collects.is_null() {
            return refuse("", "Answer the questions first");
        }
        let open: Vec<&str> =
            types.as_object().unwrap().iter().filter(|t| t.1.is_null()).map(|t| t.0.as_str()).collect();
        if !open.is_empty() {
            return refuse("", format!("Set up these types of data first: {}", open.join(", ")));
        }
        let store = self.apple.store.borrow();
        let policy = |t: &Thing| t.app == now.app && !t.text("privacyPolicyUrl").is_empty();
        if !store.all("appInfoLocalizations").any(policy) {
            return refuse("", "Enter a privacy policy URL first");
        }
        drop(store);
        let published = json!({ "collects": collects, "types": types });
        self.set_privacy(&now.app, json!({ "published": published }))
    }

    /// Takes all age answers together, as the dialog's last step sends them.
    pub(super) fn age(&self, said: &Value) -> Result<Value, Refused> {
        let id = text(said, "id");
        known(&mut self.apple.store.borrow_mut(), "ageRatingDeclarations", id)?;
        let answers = said["answers"].as_object().cloned().unwrap_or_default();
        let fits = |often: bool, v: &Value| {
            if often { v.as_str().is_some_and(|v| OFTEN.contains(&v)) } else { v.is_boolean() }
        };
        let open = AGE.iter().filter(|(name, often)| !answers.get(*name).is_some_and(|v| fits(*often, v)));
        let open: Refused = open.map(|q| (q.0.to_owned(), "Answer this question".to_owned())).collect();
        if !open.is_empty() {
            return Err(open);
        }
        if let Some(other) = answers.keys().find(|k| !AGE.iter().any(|q| q.0 == *k)) {
            return refuse(other, "There is no such question");
        }
        self.api("PATCH", &["ageRatingDeclarations", id], json!({ "attributes": answers }))
    }

    /// The export questions of a build. Once answered, they can't be taken back.
    pub(super) fn encryption(&self, said: &Value) -> Result<Value, Refused> {
        let id = text(said, "build");
        let build = known(&mut self.apple.store.borrow_mut(), "builds", id)?;
        if answered(&build) {
            return refuse("", "These questions are answered already");
        }
        let uses = text(said, "uses");
        if !ENCRYPTION.iter().any(|e| e.0 == uses) {
            return refuse("uses", "Choose an answer");
        }
        if uses == "none" {
            let about = json!({ "usesNonExemptEncryption": false });
            return self.api("PATCH", &["builds", id], json!({ "attributes": about }));
        }
        match said["france"].as_bool() {
            None => refuse("france", "Say whether the app will be available in France"),
            Some(false) if uses == "standard" => {
                let about = json!({ "usesNonExemptEncryption": true });
                self.api("PATCH", &["builds", id], json!({ "attributes": about }))
            }
            Some(_) => Ok(json!({ "next": "document" })),
        }
    }

    pub(super) fn document(&self, build: &str, name: &str) -> Result<Value, Refused> {
        let mut store = self.apple.store.borrow_mut();
        let there = known(&mut store, "builds", build)?;
        if answered(&there) {
            return refuse("", "These questions are answered already");
        }
        if !name.to_lowercase().ends_with(".pdf") {
            return refuse("file", format!("{name}: only PDF files"));
        }
        // Apple looks at it for some days, and until then the build can't be submitted.
        store.find("builds", build).unwrap().links.insert("document".to_owned(), json!(name));
        Ok(json!({}))
    }

    /// Apple has looked at a build's document and accepts it.
    pub(super) fn document_accepted(&self, said: &Value) -> Result<(), Refused> {
        let mut store = self.apple.store.borrow_mut();
        let build = known(&mut store, "builds", text(said, "build"))?;
        if !build.links.contains_key("document") {
            return refuse("", "This build has no document");
        }
        let build = store.find("builds", &build.id).unwrap();
        build.links.remove("document");
        build.attributes.insert("usesNonExemptEncryption".to_owned(), json!(true));
        Ok(())
    }
}

fn answered(build: &Thing) -> bool {
    build.attributes["usesNonExemptEncryption"].is_boolean() || build.links.contains_key("document")
}

/// What keeps a version from review, as far as declarations go.
pub(super) fn missing(store: &mut Store, app: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    if privacy(store, app).attributes["published"].is_null() {
        found.push("App Privacy: the answers aren't published");
    }
    let info = store.all("appInfos").filter(|i| i.app == app).max_by_key(|i| open(i.text("state")));
    let info = info.unwrap().clone();
    if info.linked("primaryCategory").is_empty() {
        found.push("App Information: choose a primary category");
    }
    let info = info.id;
    let age = store.all("ageRatingDeclarations").find(|a| a.linked("appInfo") == info).cloned();
    if age.is_none_or(|a| AGE.iter().any(|q| a.attributes.get(q.0).is_none_or(Value::is_null))) {
        found.push("App Information: the age rating isn't set up");
    }
    if store.find("apps", app).unwrap().text("contentRightsDeclaration").is_empty() {
        found.push("App Information: the content rights aren't set up");
    }
    let named = store.all("appInfoLocalizations").filter(|t| t.linked("appInfo") == info);
    if named.into_iter().any(|t| t.text("privacyPolicyUrl").is_empty()) {
        found.push("App Privacy: a language has no privacy policy URL");
    }
    if !store.all("appPrices").any(|p| p.app == app) {
        found.push("Pricing and Availability: there is no price");
    }
    if !store.all("appAvailabilities").any(|a| a.app == app) {
        found.push("Pricing and Availability: no countries are chosen");
    }
    found
}
