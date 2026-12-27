//! How a build gets to Apple: a place, a file in it, its parts, then Apple's work until there is a build.

use serde_json::{Map, Value, json};

use super::rules::no;
use super::store::{Store, Thing, to};
use super::{Fake, Refusal};

impl Fake {
    pub(super) fn begin(
        &self,
        store: &mut Store,
        app: &str,
        new: &Thing,
        links: Map<String, Value>,
    ) -> Result<String, Refusal> {
        let mut said = new.attributes.clone();
        if new.kind == "buildUploads" {
            let of = format!("{} {}", new.text("platform"), new.text("cfBundleShortVersionString"));
            let used = store.all("builds").any(|b| {
                b.app == app
                    && b.text("version") == new.text("cfBundleVersion")
                    && b.linked("preReleaseVersion") == of
            });
            if used {
                return no("ENTITY_ERROR.ATTRIBUTE.INVALID.DUPLICATE", "the build number is used");
            }
            said.insert("state".to_owned(), json!({ "state": "AWAITING_UPLOAD" }));
            return Ok(store.add(app, &new.kind, Value::Object(said), Value::Object(links)));
        }
        if store.all(&new.kind).any(|f| f.linked("buildUpload") == new.linked("buildUpload")) {
            return no("ENTITY_ERROR.RELATIONSHIP.INVALID", "there is a file already");
        }
        said.insert("assetDeliveryState".to_owned(), json!({ "state": "AWAITING_UPLOAD" }));
        let size = said["fileSize"].as_u64().unwrap();
        let id = store.add(app, &new.kind, Value::Object(said), Value::Object(links));
        let part = |offset: u64, length: u64| {
            json!({ "method": "PUT", "url": format!("https://files.example.com/signed/{id}"),
                "offset": offset, "length": length, "requestHeaders": [] })
        };
        let parts = json!([part(0, size / 2), part(size / 2, size - size / 2)]);
        store.find(&new.kind, &id).unwrap().attributes.insert("uploadOperations".to_owned(), parts);
        Ok(id)
    }

    /// The file is said to be complete.
    pub(super) fn arrived(&self, store: &mut Store, id: &str) -> Result<(), Refusal> {
        let file = store.find("buildUploadFiles", id).unwrap();
        let size = file.attributes["fileSize"].as_u64().unwrap();
        let half = |from: u64| self.parts.borrow().iter().any(|p| p.0 == id && p.1 == from);
        if !half(0) || !half(size / 2) {
            return no("ENTITY_ERROR.ATTRIBUTE.INVALID", "the bytes received don't match fileSize");
        }
        file.attributes.insert("assetDeliveryState".to_owned(), json!({ "state": "UPLOAD_COMPLETE" }));
        file.attributes.remove("uploadOperations");
        let upload = file.linked("buildUpload").to_owned();
        let upload = store.find("buildUploads", &upload).unwrap();
        upload.attributes.insert("state".to_owned(), json!({ "state": "PROCESSING" }));
        upload.links.insert("left".to_owned(), json!(self.slow));
        Ok(())
    }

    /// Each look brings the work nearer: an upload becomes a build, and the build is processed.
    pub(super) fn process(&self) {
        let mut store = self.store.borrow_mut();
        for b in store.things.iter_mut().filter(|t| t.kind == "builds" && t.links.contains_key("left")) {
            b.links.remove("left");
            b.attributes.insert("processingState".to_owned(), json!("VALID"));
        }
        let working = |t: &&mut Thing| {
            t.kind == "buildUploads" && t.attributes["state"]["state"] == "PROCESSING" && t.unseen == 0
        };
        let Some(upload) = store.things.iter_mut().find(working) else { return };
        let left = upload.links["left"].as_u64().unwrap();
        if left > 0 {
            upload.links.insert("left".to_owned(), json!(left - 1));
            return;
        }
        if let Some(why) = self.refuses {
            let state = json!({ "state": "FAILED", "errors": [{ "code": "90000", "description": why }] });
            upload.attributes.insert("state".to_owned(), state);
            return;
        }
        upload.attributes.insert("state".to_owned(), json!({ "state": "COMPLETE" }));
        let upload = upload.clone();
        let of = format!("{} {}", upload.text("platform"), upload.text("cfBundleShortVersionString"));
        let about = json!({ "version": upload.text("cfBundleVersion"), "processingState": "PROCESSING",
            "expired": false, "usesNonExemptEncryption": null, "buildAudienceType": "APP_STORE_ELIGIBLE" });
        let links = json!({ "app": to("apps", &upload.app), "left": 1,
            "preReleaseVersion": to("preReleaseVersions", &of) });
        store.add(&upload.app, "builds", about, links);
    }
}
