//! Submitting while something else happens at Apple: another run, a person who takes it back, a text that changes.

use std::cell::Cell;

use app_store::wire::{Request, Sent, Wire};
use asc::api::store::{OURS, Thing};
use asc::api::{Fake, Fault};
use asc::site::Site;
use serde_json::{Value, json};

use crate::bench::{Desk, Ran, in_parts, turn};
use crate::submitting::{calm, copy, once, ready, submission};

/// Lets something else happen right before a request, which it gets the number of.
pub(crate) struct Between<'a> {
    fake: &'a Fake,
    count: Cell<u32>,
    then: &'a dyn Fn(u32, &str),
}

impl<'a> Between<'a> {
    pub(crate) fn new(fake: &'a Fake, then: &'a dyn Fn(u32, &str)) -> Between<'a> {
        Between { fake, count: Cell::new(0), then }
    }
}

impl Wire for Between<'_> {
    fn send(&self, request: &Request) -> Sent {
        let n = self.count.replace(self.count.get() + 1);
        (self.then)(n, &request.url);
        self.fake.send(request)
    }
}

/// What a person does on the website, and whether it was taken.
fn person(site: &Site, page: &str, said: &Value) -> bool {
    site.answer("POST", &format!("/do/{page}"), &[], said.to_string().as_bytes()).0 == 200
}

pub(crate) fn version(fake: &Fake) -> Thing {
    let store = fake.store.borrow();
    store.all("appStoreVersions").find(|t| t.app == OURS && t.text("versionString") == "1.1").unwrap().clone()
}

pub(crate) fn type_something(fake: &Fake) {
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
    in_parts(|mine| {
        let desk = Desk::new();
        let (before, code) = ready(&desk);
        for at in (0..calm(&desk, &before, &code)).filter(|at| mine(*at)) {
            for (i, (lenient, stale)) in [(false, 0), (true, 0), (false, 9)].into_iter().enumerate() {
                if !turn(at as usize + i, 2) {
                    continue;
                }
                let mut fake = copy(&before);
                (fake.lenient, fake.stale) = (lenient, stale);
                let other = |n, _: &str| {
                    if n == at {
                        desk.submit(&code, &fake).ends(0, "Submitted: ");
                    }
                };
                // What the other one did first is refused to this one, and is no failure.
                desk.submit(&code, &Between::new(&fake, &other)).ends(0, "Submitted: ");
                once(&fake, &format!("{at} {lenient} {stale}"));
            }
        }
    });
}

#[test]
fn taken_back_while_a_run_is_under_way() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for at in (0..calm(&desk, &before, &code)).filter(|at| turn(*at as usize, 2)) {
        let site = Site::new(copy(&before), None);
        let other = |n, _: &str| {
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
        assert!(!own || !ran.said.contains("submitted nothing"), "{at}: {}", ran.said);
    }
}

/// Right after the version was sent, Apple shows for a long time how everything was before the run. Whether it
/// arrived isn't known then, and that is what it says.
#[test]
fn a_look_far_back_doesnt_deny_the_submission() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    for lost in [false, true] {
        let fake = copy(&before);
        if lost {
            fake.fault("PATCH ", 0, 1, Fault::LostAfter);
        }
        let other = |_, _: &str| {
            if !fake.submitted.borrow().is_empty() {
                fake.look_back(&before.store.borrow(), 1000);
            }
        };
        let ran = desk.submit(&code, &Between::new(&fake, &other)).ends(3, "the submission to App Review");
        assert!(!ran.said.contains("submitted nothing"), "{}", ran.said);
        assert_eq!(fake.submitted.borrow().len(), 1);
    }
}

/// Someone takes the version out of the draft: before the run that goes on with it, or on the way. It isn't put back,
/// and what they put back themselves is compared anew.
#[test]
fn taken_out_of_the_draft_on_the_way() {
    in_parts(|mine| {
        let desk = Desk::new();
        let (before, code) = ready(&desk);
        let requests = calm(&desk, &before, &code);
        let begun = copy(&before);
        begun.fault("PATCH ", 0, 1, Fault::LostBefore);
        desk.submit(&code, &begun).ends(3, "the submission to App Review");
        for at in (0..requests).filter(|at| mine(*at)) {
            let starts = [(&before, false), (&before, true), (&begun, false), (&begun, true)];
            for (i, (start, back)) in starts.into_iter().enumerate() {
                // Two of the four at each moment: one from either start.
                if !turn(at as usize + i / 2 + i, 2) {
                    continue;
                }
                let site = Site::new(copy(start), None);
                let (out, looks, seen) = (Cell::new(None), Cell::new(0), Cell::new(false));
                let other = |n, url: &str| {
                    let inside = version(&site.apple).text("appVersionState") == "READY_FOR_REVIEW";
                    // The last thing a look reads.
                    seen.set(seen.get() || (inside && out.get().is_none() && url.ends_with("/build")));
                    if n == at && inside {
                        out.set(person(&site, "remove-from-review", &submission(&site)).then_some(n));
                    }
                    if url.contains("/reviewSubmissions?") && out.get().is_some() {
                        looks.set(looks.get() + 1);
                    }
                    if back && looks.get() == 3 && url.contains("/reviewSubmissions?") {
                        type_something(&site.apple);
                        // Refused if a run that never saw it inside has put it back itself.
                        person(&site, "add-for-review", &json!({ "version": version(&site.apple).id }));
                    }
                };
                let Ran { code: ends, said } = desk.submit(&code, &Between::new(&site.apple, &other));
                let about = format!("{at} {back}: {said}");
                // Its own submission may have come first, or the version was never in the draft at that moment.
                if out.get().is_none() {
                    assert_eq!(ends, 0, "{about}");
                    continue;
                }
                if start.store.borrow().all("reviewSubmissions").count() > 0 && !seen.get() {
                    // Gone before the first look: that is a version like any other.
                    continue;
                }
                assert!(site.apple.submitted.borrow().is_empty(), "{about}");
                assert!([1, 3].contains(&ends), "{about}");
                let state = version(&site.apple).text("appVersionState").to_owned();
                assert!(back || state == "PREPARE_FOR_SUBMISSION" || looks.get() < 2, "{state} {about}");
            }
        }
    });
}

/// A person puts the version into the draft, or sends the draft, and Apple's lists are far behind. That this run is
/// refused the same step says nothing yet.
#[test]
fn an_early_refusal_isnt_the_last_word() {
    in_parts(|mine| {
        let desk = Desk::new();
        let (before, code) = ready(&desk);
        for at in (0..calm(&desk, &before, &code)).filter(|at| mine(*at)) {
            for (page, stale) in [("add-for-review", 60), ("submit", 0)] {
                let mut fake = copy(&before);
                fake.stale = stale;
                let site = Site::new(fake, None);
                let other = |n, _: &str| {
                    if n == at {
                        let mut said = submission(&site);
                        said["version"] = json!(version(&site.apple).id);
                        // Without this, only this run's own steps show late.
                        if page == "submit" {
                            let now = site.apple.store.borrow().clone();
                            site.apple.look_back(&now, 25);
                        }
                        person(&site, page, &said);
                    }
                };
                desk.submit(&code, &Between::new(&site.apple, &other)).ends(0, "Submitted: ");
                once(&site.apple, &format!("{page} {at}"));
            }
        }
    });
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
    for at in (0..calm(&desk, &before, &code)).filter(|at| turn(*at as usize, 2)) {
        let site = Site::new(copy(&before), None);
        let then = |n, _: &str| {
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
        let other = |n, _: &str| {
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
