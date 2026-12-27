//! Submitting while something else happens at Apple: another run, a person who takes it back, a text that changes.

use std::cell::Cell;

use app_store::wire::{Request, Sent, Wire};
use asc::api::Fake;
use asc::api::store::{OURS, Thing};
use asc::site::Site;
use serde_json::json;

use crate::bench::{Desk, Ran};
use crate::submitting::{calm, copy, finish, once, post, ready, submission};

/// Lets something else happen right before one request.
struct Between<'a> {
    fake: &'a Fake,
    left: Cell<u32>,
    then: &'a dyn Fn(),
}

impl Wire for Between<'_> {
    fn send(&self, request: &Request) -> Sent {
        if self.left.replace(self.left.get().wrapping_sub(1)) == 0 {
            (self.then)();
        }
        self.fake.send(request)
    }
}

#[test]
fn two_runs_at_once_submit_once() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for n in 0..calm(&desk, &before, &code) {
        let fake = copy(&before);
        let other = || drop(desk.submit(&code, &fake).ends(0, "Submitted: "));
        let wire = Between { fake: &fake, left: Cell::new(n), then: &other };
        // What the other one did first is refused to this one, and is no failure.
        desk.submit(&code, &wire).ends(0, "Submitted: ");
        finish(&desk, &code, &fake, &format!("{n}"));
        once(&fake, &format!("{n}"));
    }
}

#[test]
fn taken_back_while_a_run_is_under_way() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for n in 0..calm(&desk, &before, &code) {
        let site = Site::new(copy(&before), None);
        let other = || {
            desk.submit(&code, &site.apple).ends(0, "Submitted: ");
            post(&site, "/do/remove-from-review", &submission(&site));
        };
        let wire = Between { fake: &site.apple, left: Cell::new(n), then: &other };
        let ran = desk.submit(&code, &wire);
        assert_eq!(site.apple.submitted.borrow().len(), 1, "{n}: {}", ran.said);
        assert_ne!(ran.code, 0, "{n}: {}", ran.said);
    }
}

/// Somebody changes a text between the comparison and the moment the version is locked.
#[test]
fn what_changed_at_the_last_moment_isnt_submitted() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let mut late = 0;
    for n in 0..calm(&desk, &before, &code) {
        let fake = copy(&before);
        let other = || {
            let mut store = fake.store.borrow_mut();
            let closed = ["READY_FOR_REVIEW", "WAITING_FOR_REVIEW"];
            let ours = |t: &&Thing| t.app == OURS && t.text("versionString") == "1.1";
            let version = store.all("appStoreVersions").find(ours).unwrap().clone();
            if closed.contains(&version.text("appVersionState")) {
                return;
            }
            let words = store.under(&version.id, "appStoreVersionLocalizations")[0].id.clone();
            let words = store.find("appStoreVersionLocalizations", &words).unwrap();
            words.attributes.insert("description".to_owned(), json!("Someone typed this."));
        };
        let wire = Between { fake: &fake, left: Cell::new(n), then: &other };
        let Ran { code: ends, said } = desk.submit(&code, &wire);
        if said.contains("Someone typed this.") {
            assert_eq!(ends, 1, "{n}: {said}");
            assert!(fake.submitted.borrow().is_empty(), "{n}: {said}");
            late += u32::from(said.contains("this changed after it was compared"));
        } else {
            assert_eq!(ends, 0, "{n}: {said}");
            assert!(
                !fake.store.borrow().things.iter().any(|t| t.text("description") == "Someone typed this."),
                "{n}"
            );
        }
    }
    assert!(late > 0);
}
