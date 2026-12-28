//! What is about the whole account, and what can't be taken back: an agreement, who has access, and the release of a
//! version that App Review approved. Two more pages say what their button does where nobody looks.

use serde_json::{Value, json};

use super::review::on_the_store;
use super::{Refused, Site, known, refuse, text};

const ROLES: [&str; 4] = ["Admin", "App Manager", "Developer", "Marketing"];

impl Site {
    /// What the pages that belong to no app show.
    pub(super) fn account(&self) -> Value {
        json!({ "agreement": self.agreement.get(), "may": self.may("access"), "roles": ROLES,
            "people": *self.people.borrow() })
    }

    pub(super) fn accept(&self, said: &Value) -> Result<Value, Refused> {
        if !self.agreement.get() {
            return refuse("", "No agreement waits to be accepted");
        }
        if said["read"] != true {
            return refuse("read", "Confirm that you have read it");
        }
        self.agreement.set(false);
        Ok(json!({}))
    }

    /// Lets one more person into the account.
    pub(super) fn access(&self, said: &Value) -> Result<Value, Refused> {
        let mut wrong: Refused = Vec::new();
        for (field, words) in [("name", "Enter a name"), ("email", "Enter an email address")] {
            if text(said, field).is_empty() {
                wrong.push((field.to_owned(), words.to_owned()));
            }
        }
        if !ROLES.contains(&text(said, "role")) {
            wrong.push(("role".to_owned(), "Choose a role".to_owned()));
        }
        if !wrong.is_empty() {
            return Err(wrong);
        }
        self.people.borrow_mut().push(json!({ "name": text(said, "name"), "role": text(said, "role") }));
        Ok(json!({}))
    }

    /// Puts an approved version on the store that waited for this.
    pub(super) fn release(&self, said: &Value) -> Result<Value, Refused> {
        self.signed()?;
        let mut store = self.apple.store.borrow_mut();
        let version = known(&mut store, "appStoreVersions", text(said, "version"))?;
        if version.text("appVersionState") != "PENDING_DEVELOPER_RELEASE" {
            return refuse("", "This version doesn't wait to be released");
        }
        on_the_store(&mut store, &version);
        Ok(json!({}))
    }
}
