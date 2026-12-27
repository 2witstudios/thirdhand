//! What gets in the way of submitting again: a person who opens the version once more, reads from before the rejection,
//! and other things that come into the submission.

use std::cell::Cell;

use asc::api::store::Store;
use asc::api::{Fake, Fault};
use asc::site::Site;
use serde_json::{Value, json};

use crate::bench::{Desk, Ran, turn};
use crate::racing::{Between, type_something, version};
use crate::resubmitting::{APPLES, calm, like, sent_back};
use crate::submitting::{self, copy, once, post, ready, submission};

fn set(fake: &Fake, kind: &str, name: &str, value: &str) {
    let mut store = fake.store.borrow_mut();
    for t in store.things.iter_mut().filter(|t| t.kind == kind && t.app == "1001") {
        if t.text("versionString") != "1.0" {
            t.attributes.insert(name.to_owned(), json!(value));
        }
    }
}

/// The one thing in the submission that is about our version, or that isn't.
fn item(fake: &Fake, ours: bool) -> Value {
    let store = fake.store.borrow();
    let mut all = store.all("reviewSubmissionItems");
    json!({ "item": all.find(|i| i.linked("appStoreVersion").is_empty() != ours).unwrap().id })
}

/// A run that marked the version and then lost the submission on its way.
fn begun(desk: &Desk, before: &Fake, code: &str) -> Fake {
    let fake = copy(before);
    fake.fault("PATCH /v1/reviewSubmissions/", 0, 1, Fault::LostBefore);
    desk.submit(code, &fake).ends(3, "the submission to App Review");
    assert_eq!(version(&fake).text("appVersionState"), "READY_FOR_REVIEW");
    copy(&fake)
}

/// Whoever presses Edit after the version was marked doesn't want it sent: at any request, in the run that marked it
/// and in the one that goes on after it.
#[test]
fn a_version_that_someone_opens_again_isnt_sent() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let requests = calm(&desk, &before, &code);
    let begun = begun(&desk, &before, &code);
    let (mut opened, mut tried) = (0, 0);
    for (i, start) in [&before, &begun].into_iter().enumerate() {
        for at in (0..requests).filter(|at| turn(*at as usize + i, 3)) {
            tried += 1;
            let site = Site::new(copy(start), None);
            let done = Cell::new(false);
            let (seen, early) = (Cell::new(false), Cell::new(false));
            // Whether a look came after it was opened, and whether it was sent even so.
            let (looked, sent) = (Cell::new(false), Cell::new(false));
            let other = |n, url: &str| {
                looked.set(looked.get() || (done.get() && url.contains("/reviewSubmissions?")));
                let sends = url.contains("/reviewSubmissions/") && !url.contains("/items");
                sent.set(sent.get() || (looked.get() && sends));
                if n >= at
                    && !done.get()
                    && version(&site.apple).text("appVersionState") == "READY_FOR_REVIEW"
                {
                    let edit = item(&site.apple, true).to_string();
                    done.set(site.answer("POST", "/do/edit-item", &[], edit.as_bytes()).0 == 200);
                    early.set(!seen.get());
                }
                // The last thing a look reads.
                let ready = version(&site.apple).text("appVersionState") == "READY_FOR_REVIEW";
                seen.set(seen.get() || (ready && !done.get() && url.ends_with("/build")));
            };
            let ran = desk.submit(&code, &Between::new(&site.apple, &other));
            let about = format!("{at}: {}", ran.said);
            if !done.get() {
                assert_eq!(ran.code, 0, "{about}");
                continue;
            }
            if early.get() && std::ptr::eq(start, &begun) {
                // Opened before the second run's first look: to that run it is a rejected version like any other, and
                // the skill says to ask first.
                continue;
            }
            opened += 1;
            assert!(early.get() || !sent.get(), "{about}");
            // Opened at the very request that sends it: Apple's refusal is what is said.
            assert!(!ran.said.contains("refused the submission") || ran.code == 1, "{about}");
            assert!(site.apple.submitted.borrow().is_empty() && [1, 3].contains(&ran.code), "{about}");
            assert_eq!(version(&site.apple).text("appVersionState"), "REJECTED", "{about}");
        }
    }
    assert!(2 * opened > tried, "{opened} of {tried}");
}

/// Opened, changed and put back while the run looks: it is compared anew.
#[test]
fn what_was_changed_and_put_back_is_compared_again() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let begun = begun(&desk, &before, &code);
    let (mut changed, mut tried) = (0, 0);
    for (i, start) in [&before, &begun].into_iter().enumerate() {
        for at in (0..calm(&desk, &before, &code)).filter(|at| turn(*at as usize + i, 3)) {
            tried += 1;
            let site = Site::new(copy(start), None);
            let (looks, seen) = (Cell::new(None), Cell::new(false));
            let other = |n, url: &str| {
                let ready = version(&site.apple).text("appVersionState") == "READY_FOR_REVIEW";
                if n == at && ready && seen.get() {
                    post(&site, "/do/edit-item", &item(&site.apple, true));
                    looks.set(Some(0));
                }
                if url.contains("/reviewSubmissions?") {
                    looks.set(looks.get().map(|l| l + 1));
                    if looks.get() == Some(3) {
                        type_something(&site.apple);
                        post(&site, "/do/add-for-review", &item(&site.apple, true));
                    }
                }
                seen.set(seen.get() || (ready && url.ends_with("/build")));
            };
            let ran = desk.submit(&code, &Between::new(&site.apple, &other));
            if looks.get().is_none() {
                assert_eq!(ran.code, 0, "{at}: {}", ran.said);
                continue;
            }
            changed += 1;
            assert!(
                site.apple.submitted.borrow().is_empty() && [1, 3].contains(&ran.code),
                "{at}: {}",
                ran.said
            );
        }
    }
    assert!(5 * changed > tried, "{changed} of {tried}");
}

/// Once Apple has shown the mark, its absence means something: not even the submission is tried.
#[test]
fn an_opened_version_isnt_taken_for_a_mark_that_doesnt_show() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let site = Site::new(begun(&desk, &before, &code), None);
    let other = |_, url: &str| {
        // The comparison before the submission has begun, so the mark was seen.
        if url.contains("/appInfos") && version(&site.apple).text("appVersionState") == "READY_FOR_REVIEW" {
            post(&site, "/do/edit-item", &item(&site.apple, true));
        }
    };
    let ran = desk.submit(&code, &Between::new(&site.apple, &other)).ends(1, "or opened it again");
    assert!(ran.said.contains("This run submitted nothing"), "{}", ran.said);
    assert_eq!(site.apple.writes(), Vec::<String>::new());
}

/// The submission arrives, and then Apple shows for long how everything was before the mark. The run doesn't mark it
/// again, and doesn't say that nothing was sent, whatever else differs.
#[test]
fn a_look_behind_the_mark_doesnt_deny_the_submission() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    for (start, typed) in
        [(copy(&before), false), (begun(&desk, &before, &code), false), (begun(&desk, &before, &code), true)]
    {
        for fault in [None, Some(Fault::LostAfter)] {
            let fake = copy(&start);
            if let Some(fault) = fault {
                fake.fault("PATCH /v1/reviewSubmissions/", 0, 1, fault);
            }
            let past = copy(&before);
            if typed {
                type_something(&past);
            }
            let past: Store = past.store.borrow().clone();
            let after = Cell::new(None);
            let other = |_, _: &str| {
                if !fake.submitted.borrow().is_empty() {
                    fake.look_back(&past, 1000);
                    after.set(after.get().or(Some(fake.writes().len())));
                }
            };
            let ran =
                desk.submit(&code, &Between::new(&fake, &other)).ends(3, "the submission to App Review");
            assert!(
                !ran.said.contains("submitted nothing") && !ran.said.contains("Not submitted:"),
                "{}",
                ran.said
            );
            assert_eq!(Some(fake.writes().len()), after.get(), "{}", ran.said);
            assert_eq!(fake.submitted.borrow().len(), 1);
        }
    }
}

/// Before the rejection it was waiting too. A look at that time isn't taken for the new submission.
#[test]
fn a_look_before_the_rejection_isnt_the_new_submission() {
    let desk = Desk::new();
    let (first, code) = ready(&desk);
    let site = Site::new(first, None);
    desk.submit(&code, &site.apple).ends(0, "Submitted: ");
    let waiting = site.apple.store.borrow().clone();
    post(&site, "/practice/reject", &json!({}));
    let code = desk.run("submit", &site.apple).ends(1, "App Review rejected").code_said();
    for (i, apple) in APPLES.into_iter().enumerate() {
        for at in (0..calm(&desk, &site.apple, &code)).filter(|at| turn(*at as usize + i, 3)) {
            let fake = like(&site.apple, apple);
            let begun = Cell::new(false);
            let other = |n, url: &str| {
                // From the second look on: the first one is before any code is checked.
                begun.set(begun.get() || (n > 5 && url.contains("/reviewSubmissions?")));
                if n == at && begun.get() {
                    fake.look_back(&waiting, 15);
                }
            };
            let ran = desk.submit(&code, &Between::new(&fake, &other)).ends(0, "Submitted: ");
            once(&fake, &format!("{at} {apple:?}: {}", ran.said));
        }
    }
}

/// Apple perhaps calls a submission that is mended ready for review, like a draft. The first code doesn't fit again.
#[test]
fn a_mended_submission_is_no_draft() {
    let desk = Desk::new();
    let (first, old) = ready(&desk);
    let site = Site::new(first, None);
    desk.submit(&old, &site.apple).ends(0, "Submitted: ");
    post(&site, "/practice/reject", &json!({}));
    post(&site, "/do/add-for-review", &json!({ "version": version(&site.apple).id }));
    set(&site.apple, "reviewSubmissions", "state", "READY_FOR_REVIEW");
    let ran = desk.submit(&old, &site.apple).ends(1, "The code is for something else");
    assert!(ran.said.contains("starts a new review") && ran.said.contains("within the hour"), "{}", ran.said);
    assert_eq!(site.apple.submitted.borrow().len(), 1);
    desk.submit(&ran.code_said(), &site.apple).ends(0, "Submitted: ");
}

/// The statuses don't fit together for a moment after the comparison, and a text changes in it: compared again.
#[test]
fn it_is_compared_again_after_a_muddle() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let fake = begun(&desk, &before, &code);
    let looks = Cell::new(0);
    let other = |_, url: &str| {
        if url.contains("/reviewSubmissions?") {
            looks.set(looks.get() + 1);
            match looks.get() {
                3 => {
                    set(&fake, "appStoreVersions", "appVersionState", "DEVELOPER_REJECTED");
                    type_something(&fake);
                }
                4 => set(&fake, "appStoreVersions", "appVersionState", "READY_FOR_REVIEW"),
                _ => {}
            }
        }
    };
    desk.submit(&code, &Between::new(&fake, &other)).ends(1, "this changed after it was compared");
    assert!(fake.submitted.borrow().is_empty());
}

/// If Apple took the mark and doesn't show it, a few looks come before the submission is tried.
#[test]
fn a_mark_that_doesnt_show_is_waited_for() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let fake = like(&before, APPLES[1]);
    let looks = Cell::new(0);
    let other = |_, url: &str| {
        if fake.writes().len() == 1 && url.contains("/reviewSubmissions?") {
            looks.set(looks.get() + 1);
        }
    };
    desk.submit(&code, &Between::new(&fake, &other)).ends(0, "Submitted: ");
    assert!(looks.get() >= 8, "{}", looks.get());
}

/// A text changes between the first comparison and the mark: nothing is marked.
#[test]
fn it_is_compared_right_before_the_mark() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let fake = copy(&before);
    let looks = Cell::new(0);
    let other = |_, url: &str| {
        looks.set(looks.get() + u32::from(url.contains("/reviewSubmissions?")));
        if looks.get() == 2 {
            type_something(&fake);
        }
    };
    desk.submit(&code, &Between::new(&fake, &other)).ends(1, "this changed after it was compared");
    assert_eq!(fake.writes(), Vec::<String>::new());
}

/// Somebody puts an event into the draft at any request. It is kept back, or said when it went along.
#[test]
fn what_someone_adds_to_the_draft_is_never_kept_quiet() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let (mut kept, mut slipped) = (0, 0);
    for at in 0..submitting::calm(&desk, &before, &code) {
        let site = Site::new(copy(&before), None);
        let done = Cell::new(false);
        let other = |n, _: &str| {
            if n == at {
                done.set(site.answer("POST", "/practice/beside", &[], br#"{"name":"Winter week"}"#).0 == 200);
            }
        };
        let Ran { code: ends, said } = desk.submit(&code, &Between::new(&site.apple, &other));
        if !done.get() {
            assert_eq!(ends, 0, "{at}: {said}");
            continue;
        }
        assert!(said.contains("in-app event Winter week"), "{at}: {said}");
        if site.apple.submitted.borrow().is_empty() {
            assert!([3, 4].contains(&ends), "{at}: {said}");
            kept += 1;
        } else {
            assert!(
                ends == 1 && said.contains("wasn't named before") && said.contains("Submitted: "),
                "{at}: {said}"
            );
            slipped += 1;
            // Asked again, it is still said.
            desk.submit(&code, &site.apple).ends(0, "In the same submission: in-app event Winter week");
        }
    }
    assert!(kept > 0 && slipped > 0, "{kept} {slipped}");
}

/// Apple's statuses that don't fit together get no code, and nothing false is said about them.
#[test]
fn no_code_while_the_statuses_dont_fit() {
    let desk = Desk::new();
    let (before, _) = ready(&desk);
    let site = Site::new(copy(&before), None);
    post(&site, "/do/add-for-review", &json!({ "version": version(&site.apple).id }));
    post(&site, "/practice/beside", &json!({ "name": "Winter week" }));
    post(&site, "/do/submit", &submission(&site));
    post(&site, "/practice/reject", &json!({ "beside": true }));
    for (status, ends, says) in [
        ("IN_REVIEW", 4, "both wait: in-app event Winter week."),
        ("WAITING_FOR_REVIEW", 4, "both wait: in-app event Winter week."),
        ("DEVELOPER_REJECTED", 1, "doesn't fit its submission yet. Look again"),
    ] {
        set(&site.apple, "appStoreVersions", "appVersionState", status);
        let ran = desk.run("submit", &site.apple).ends(ends, says);
        assert!(!ran.said.contains("code    ") && !ran.said.contains("accepted"), "{}", ran.said);
    }
    // And the status is somebody's as soon as anything was rejected.
    set(&site.apple, "appStoreVersions", "appVersionState", "IN_REVIEW");
    set(&site.apple, "reviewSubmissions", "state", "IN_REVIEW");
    desk.run("status", &site.apple).ends(4, "rejected in-app event Winter week");
}

/// Taken out of its submission it can't go back in, and starts like a new one.
#[test]
fn a_rejected_version_that_was_removed_starts_anew() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let site = Site::new(before, None);
    let item = site.apple.store.borrow().all("reviewSubmissionItems").next().unwrap().id.clone();
    post(&site, "/do/remove-item", &json!({ "item": item }));
    let ran = desk.submit(&code, &site.apple).ends(1, "The code is for something else");
    site.apple.submitted.borrow_mut().clear();
    desk.submit(&ran.code_said(), &site.apple).ends(0, "Submitted: ");
    once(&site.apple, "");
    assert_eq!(site.apple.store.borrow().all("reviewSubmissions").count(), 2);
}
