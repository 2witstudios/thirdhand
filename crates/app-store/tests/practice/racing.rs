//! Submitting while something else happens at Apple: another run, a person who takes it back, a text that changes.

use std::cell::Cell;

use app_store::wire::{Request, Sent, Wire};
use asc::api::Fake;
use asc::api::store::{OURS, Thing};
use asc::site::Site;
use serde_json::{Value, json};

use crate::bench::{Desk, Ran};
use crate::submitting::{calm, copy, once, ready};

/// Lets something else happen right before a request, which it gets the number of.
struct Between<'a> {
    fake: &'a Fake,
    count: Cell<u32>,
    then: &'a dyn Fn(u32),
}

impl<'a> Between<'a> {
    fn new(fake: &'a Fake, then: &'a dyn Fn(u32)) -> Between<'a> {
        Between { fake, count: Cell::new(0), then }
    }
}

impl Wire for Between<'_> {
    fn send(&self, request: &Request) -> Sent {
        let n = self.count.replace(self.count.get() + 1);
        (self.then)(n);
        self.fake.send(request)
    }
}

/// What a person does on the website, and whether it was taken.
fn person(site: &Site, page: &str, said: &Value) -> bool {
    site.answer("POST", &format!("/do/{page}"), &[], said.to_string().as_bytes()).0 == 200
}

fn submission(site: &Site) -> Value {
    let store = site.apple.store.borrow();
    json!({ "submission": store.all("reviewSubmissions").last().map(|s| s.id.clone()) })
}

fn version(fake: &Fake) -> Thing {
    let store = fake.store.borrow();
    store.all("appStoreVersions").find(|t| t.app == OURS && t.text("versionString") == "1.1").unwrap().clone()
}

fn type_something(fake: &Fake) {
    let version = version(fake).id;
    let mut store = fake.store.borrow_mut();
    let words = store.under(&version, "appStoreVersionLocalizations")[0].id.clone();
    let words = store.find("appStoreVersionLocalizations", &words).unwrap();
    words.attributes.insert("description".to_owned(), json!("Someone typed this."));
}

/// The second run comes whole before any one request of the first: on a strict Apple, on a lenient one, and on one
/// whose reads lag behind.
#[test]
fn two_runs_at_once_submit_once() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for at in 0..calm(&desk, &before, &code) {
        for (lenient, stale) in [(false, 0), (true, 0), (false, 9)] {
            let mut fake = copy(&before);
            (fake.lenient, fake.stale) = (lenient, stale);
            let other = |n| {
                if n == at {
                    desk.submit(&code, &fake).ends(0, "Submitted: ");
                }
            };
            // What the other one did first is refused to this one, and is no failure.
            desk.submit(&code, &Between::new(&fake, &other)).ends(0, "Submitted: ");
            once(&fake, &format!("{at} {lenient} {stale}"));
        }
    }
}

#[test]
fn taken_back_while_a_run_is_under_way() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for at in 0..calm(&desk, &before, &code) {
        let site = Site::new(copy(&before), None);
        let other = |n| {
            if n == at {
                desk.submit(&code, &site.apple).ends(0, "Submitted: ");
                assert!(person(&site, "remove-from-review", &submission(&site)));
            }
        };
        let ran = desk.submit(&code, &Between::new(&site.apple, &other));
        assert_eq!(site.apple.submitted.borrow().len(), 1, "{at}: {}", ran.said);
        // Its own submission, taken back when it had already seen Apple's status.
        let own = ran.said.contains("wrote   the submission to App Review");
        assert!([1, 3].contains(&ran.code) || (own && ran.code == 0), "{at}: {}", ran.said);
    }
}

/// Someone takes the version out of the draft. It isn't put back, and what they put back themselves is compared anew.
#[test]
fn taken_out_of_the_draft_on_the_way() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for at in 0..calm(&desk, &before, &code) {
        for back in [false, true] {
            let site = Site::new(copy(&before), None);
            let out = Cell::new(false);
            let other = |n| {
                if n == at && version(&site.apple).text("appVersionState") == "READY_FOR_REVIEW" {
                    out.set(person(&site, "remove-from-review", &submission(&site)));
                }
                // Long enough for one look to see it gone.
                if n == at + 12 && back && out.get() {
                    type_something(&site.apple);
                    assert!(person(&site, "add-for-review", &json!({ "version": version(&site.apple).id })));
                }
            };
            let Ran { code: ends, said } = desk.submit(&code, &Between::new(&site.apple, &other));
            if out.get() {
                // Out and back in while everything was being compared: no look saw it, and the last one says so.
                let late = back && said.contains("What App Review has isn't what the brief says");
                assert!(late || site.apple.submitted.borrow().is_empty(), "{at} {back}: {said}");
                assert!([1, 3].contains(&ends), "{at} {back}: {said}");
                // Refused when the draft was empty at the very moment it was sent.
                let known = ["Someone typed this.", "Apple refused it"].iter().any(|w| said.contains(w));
                assert!(!back || known, "{at}: {said}");
            } else {
                assert_eq!(ends, 0, "{at} {back}: {said}");
            }
        }
    }
}

/// Someone submits another build on the website. That is never reported as the brief's.
#[test]
fn another_build_that_someone_submits_is_said() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let other = |site: &Site| {
        let version = version(&site.apple).id;
        let mut newer = {
            let store = site.apple.store.borrow();
            store.all("builds").find(|b| b.app == OURS && b.text("version") == "57").unwrap().clone()
        };
        newer.attributes.insert("version".to_owned(), json!("58"));
        let build =
            site.apple.store.borrow_mut().add(OURS, "builds", json!(newer.attributes), json!(newer.links));
        person(site, "remove-from-review", &submission(site));
        person(site, "build", &json!({ "version": version, "build": build }))
            && person(site, "add-for-review", &json!({ "version": version }))
            && person(site, "submit", &submission(site))
    };
    for at in 0..calm(&desk, &before, &code) {
        let site = Site::new(copy(&before), None);
        let then = |n| {
            if n == at {
                assert!(other(&site), "{at}");
            }
        };
        let Ran { code: ends, said } = desk.submit(&code, &Between::new(&site.apple, &then));
        let own = site.apple.submitted.borrow().len() == 2;
        // Ours was submitted, and then taken back and replaced while the last look was already over.
        assert!(ends == 1 || (own && ends == 0), "{at}: {said}");
        assert!(own || !said.contains("build 57 is"), "{at}: {said}");
    }
    let site = Site::new(copy(&before), None);
    assert!(other(&site));
    let ran = desk.submit(&code, &site.apple).ends(1, "What App Review has isn't what the brief says");
    assert!(ran.said.contains("1.1 build 58 is WAITING_FOR_REVIEW"), "{}", ran.said);
    site.answer("POST", "/practice/approve", &[], b"{}");
    desk.submit(&code, &site.apple)
        .ends(1, "build 58 is READY_FOR_DISTRIBUTION at Apple. It was submitted before. The");
}

/// Somebody changes a text at any moment. Apple perhaps locks only the pictures of a version in a draft, so this can
/// come too late to be kept back. It is never kept quiet.
#[test]
fn what_changed_on_the_way_is_always_said() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let (mut kept, mut late) = (0, 0);
    for at in 0..calm(&desk, &before, &code) {
        let fake = copy(&before);
        let changed = Cell::new(false);
        let other = |n| {
            if n == at && version(&fake).text("appVersionState") != "WAITING_FOR_REVIEW" {
                type_something(&fake);
                changed.set(true);
            }
        };
        let Ran { code: ends, said } = desk.submit(&code, &Between::new(&fake, &other));
        if !changed.get() {
            assert_eq!(ends, 0, "{at}: {said}");
            continue;
        }
        assert!(ends == 1 && said.contains("Someone typed this."), "{at}: {said}");
        if fake.submitted.borrow().is_empty() {
            kept += u32::from(said.contains("this changed after it was compared"));
        } else {
            assert!(
                said.contains("What App Review has isn't what the brief says. Submitted: "),
                "{at}: {said}"
            );
            late += 1;
        }
    }
    assert!(kept > 0 && late > 0, "{kept} {late}");
}
