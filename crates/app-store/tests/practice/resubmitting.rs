//! Submitting again after a rejection: in the same submission, once for each yes, and only what is mended.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

use asc::api::{Fake, Fault};
use asc::site::Site;
use serde_json::{Value, json};

use crate::bench::{Desk, Ran, in_parts};
use crate::racing::{Between, type_something, version};
use crate::submitting::{copy, finish, once, post, ready, submission};

/// How Apple may behave where nobody knows: renews the time it was sent, shows the mark, takes things twice.
pub(crate) const APPLES: [(bool, bool, bool); 3] =
    [(true, true, false), (false, false, true), (true, false, false)];

/// The first, and one of the others in turn: for the long tests, which go through every request.
pub(crate) fn two(n: u32) -> [(bool, bool, bool); 2] {
    [APPLES[0], APPLES[1 + n as usize % 2]]
}

pub(crate) fn like(before: &Fake, (renews, shows_mended, lenient): (bool, bool, bool)) -> Fake {
    let mut fake = copy(before);
    (fake.renews, fake.shows_mended, fake.lenient) = (renews, shows_mended, lenient);
    fake
}

/// An account whose version App Review rejected in this way, and the code to submit it again.
pub(crate) fn sent_back(desk: &Desk, how: &Value) -> (Fake, String) {
    let (fake, code) = ready(desk);
    let site = Site::new(fake, None);
    desk.submit(&code, &site.apple).ends(0, "Submitted: ");
    post(&site, "/practice/reject", how);
    let ran = desk.submit(&code, &site.apple).ends(1, "The code is for something else");
    assert!(ran.said.contains("starts a new review") && ran.said.contains("within the hour"), "{}", ran.said);
    assert_ne!(ran.code_said(), code);
    (site.apple, ran.code_said())
}

/// How many requests a run without trouble makes.
pub(crate) fn calm(desk: &Desk, before: &Fake, code: &str) -> u32 {
    let fake = copy(before);
    let ran = desk.submit(code, &fake).ends(0, "Submitted: ");
    assert!(ran.said.contains("wrote   the mark that the version is mended"), "{}", ran.said);
    assert!(ran.said.contains("sent 2026-12-26T10:00:00Z"), "{}", ran.said);
    once(&fake, "calm");
    let writes = fake.writes();
    assert_eq!(writes.len(), 2, "{writes:?}");
    assert!(writes[0].starts_with("PATCH /v1/reviewSubmissionItems/"), "{writes:?}");
    assert!(writes[1].starts_with("PATCH /v1/reviewSubmissions/"), "{writes:?}");
    u32::try_from(fake.log.borrow().len()).unwrap()
}

#[test]
fn both_kinds_of_rejection_go_again_in_the_same_submission() {
    let desk = Desk::new();
    for how in [json!({}), json!({ "texts": true })] {
        let (before, code) = sent_back(&desk, &how);
        for apple in APPLES {
            let fake = like(&before, apple);
            desk.submit(&code, &fake).ends(0, "Submitted: ");
            once(&fake, &format!("{how} {apple:?}"));
            assert_eq!(fake.store.borrow().all("reviewSubmissions").count(), 1);
            desk.submit(&code, &fake).ends(0, "is WAITING_FOR_REVIEW at Apple");
            assert_eq!(fake.submitted.borrow().len(), 1);
        }
    }
}

#[test]
fn a_fault_at_any_request_never_makes_two_reviews() {
    let faults = [
        Fault::LostAfter,
        Fault::LostBefore,
        Fault::DoneBut500,
        Fault::NotSent,
        Fault::Status(503),
        Fault::Late(2),
        Fault::Late(40),
        Fault::Late(150),
        Fault::Late(300),
    ];
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let requests = calm(&desk, &before, &code);
    let (store, tried) = (before.store.borrow().clone(), AtomicU32::new(0));
    in_parts(|mine| {
        let desk = Desk::new();
        let before = Fake::new();
        before.store.replace(store.clone());
        for n in (0..requests).filter(|n| mine(*n)) {
            for fault in faults {
                for apple in two(n) {
                    let fake = like(&before, apple);
                    fake.fault("", n, 1, fault);
                    let about = format!("{fault:?} at {n}, {apple:?}");
                    finish(&desk, &code, &fake, &about);
                    once(&fake, &about);
                    tried.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    });
    let tried = tried.into_inner();
    println!("{tried} faults, one new review each");
    assert!(tried > 900, "{tried}");
}

/// The connection is gone from one request on, and reads lag behind. The next run finishes it.
#[test]
fn a_run_that_ended_anywhere_goes_on() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let (requests, store) = (calm(&desk, &before, &code), before.store.borrow().clone());
    in_parts(|mine| {
        let desk = Desk::new();
        let before = Fake::new();
        before.store.replace(store.clone());
        for n in (0..requests).filter(|n| mine(*n)) {
            for apple in two(n) {
                for last in [Fault::NotSent, Fault::LostAfter, Fault::LostBefore] {
                    let mut fake = like(&before, apple);
                    fake.stale = n % 7;
                    fake.fault("", n, 1, last);
                    fake.fault("", n, u32::MAX, Fault::NotSent);
                    let ran = desk.submit(&code, &fake);
                    let about = format!("{last:?} from {n}, {apple:?}: {}", ran.said);
                    assert!(
                        ran.code == 3 || (ran.code == 1 && fake.submitted.borrow().is_empty()),
                        "{about}"
                    );
                    let mut next = like(&fake, apple);
                    (next.stale, next.submitted) = (n % 7, fake.submitted.clone());
                    finish(&desk, &code, &next, &about);
                    once(&next, &about);
                }
            }
        }
    });
}

#[test]
fn the_code_is_for_this_rejection_and_this_hour() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let start = desk.now.get();
    // Good in this hour and the next, and then no more.
    for (later, good) in [(0, true), (3600, true), (7200, false), (90_000, false)] {
        desk.now.set(start + later);
        let fake = copy(&before);
        desk.submit(&code, &fake).ends(u8::from(!good), if good { "Submitted: " } else { "it is too old" });
        assert_eq!(fake.submitted.borrow().len(), usize::from(good));
        assert_eq!(fake.writes().len(), if good { 2 } else { 0 });
    }
    // A second rejection needs a second yes. If Apple doesn't renew the time, only the hours see to that.
    for (renews, later, fits) in [(true, 0, false), (false, 7200, false), (false, 0, true)] {
        desk.now.set(start);
        let site = Site::new(like(&before, (renews, true, false)), None);
        desk.submit(&code, &site.apple).ends(0, "Submitted: ");
        post(&site, "/practice/reject", &json!({}));
        desk.now.set(start + later);
        let ran = desk.submit(&code, &site.apple);
        assert_eq!(
            (ran.code, site.apple.submitted.borrow().len()),
            if fits { (0, 2) } else { (1, 1) },
            "{}",
            ran.said
        );
    }
}

/// Apple lets a rejected item be edited once, so nothing is marked while anything differs.
#[test]
fn nothing_is_marked_as_mended_that_isnt() {
    let desk = Desk::new();
    let (before, _) = sent_back(&desk, &json!({}));
    let fake = copy(&before);
    let better = desk.with("Faster search.", "Better search.");
    better.run("submit", &fake).ends(1, "differs en-US whats_new");
    assert_eq!(fake.writes(), Vec::<String>::new());
    better.run("fill", &fake).ends(0, "read back from Apple");
    let code = better.run("submit", &fake).ends(1, "App Review rejected this version").code_said();
    better.submit(&code, &fake).ends(0, "Submitted: ");
    once(&fake, "");
}

/// Somebody changes a text at any moment: kept back, or said when it came too late.
#[test]
fn what_changed_on_the_way_is_said() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let (mut unmarked, mut marked, mut late) = (0, 0, 0);
    for at in 0..calm(&desk, &before, &code) {
        for apple in APPLES {
            let fake = like(&before, apple);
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
            assert!(ends == 1 && said.contains("Someone typed this."), "{at} {apple:?}: {said}");
            match (fake.submitted.borrow().len(), fake.writes().len()) {
                (0, 0) => unmarked += 1,
                (0, _) => marked += 1,
                _ => late += 1,
            }
        }
    }
    assert!(unmarked > 0 && marked > 0 && late > 0, "{unmarked} {marked} {late}");
}

/// Another run, or the person on the website, comes before any request.
#[test]
fn someone_else_sends_it_meanwhile() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let (requests, store) = (calm(&desk, &before, &code), before.store.borrow().clone());
    let sent = AtomicU32::new(0);
    in_parts(|mine| {
        let desk = Desk::new();
        let before = Fake::new();
        before.store.replace(store.clone());
        for at in (0..requests).filter(|n| mine(*n)) {
            for apple in two(at) {
                for website in [false, true] {
                    let site = Site::new(like(&before, apple), None);
                    let other = |n, _: &str| {
                        if n != at {
                            return;
                        }
                        if website {
                            let ours = json!({ "version": version(&site.apple).id }).to_string();
                            site.answer("POST", "/do/add-for-review", &[], ours.as_bytes());
                            let whole = submission(&site).to_string();
                            let done = site.answer("POST", "/do/submit", &[], whole.as_bytes()).0 == 200;
                            // Refused only when this run was faster.
                            assert_eq!(site.apple.submitted.borrow().len(), 1);
                            sent.fetch_add(u32::from(done), Ordering::Relaxed);
                        } else {
                            desk.submit(&code, &site.apple).ends(0, "Submitted: ");
                        }
                    };
                    desk.submit(&code, &Between::new(&site.apple, &other)).ends(0, "Submitted: ");
                    once(&site.apple, &format!("{at} {apple:?} {website}"));
                }
            }
        }
    });
    assert!(sent.into_inner() > requests, "the person was hardly ever first");
}

#[test]
fn a_refusal_of_the_mark_or_the_submission_is_said() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    for (at, writes, edit) in
        [("/v1/reviewSubmissionItems", 1, false), ("PATCH /v1/reviewSubmissions/", 2, true)]
    {
        let fake = copy(&before);
        fake.fault(&format!("PATCH {}", at.trim_start_matches("PATCH ")), 0, 9, Fault::Status(409));
        let ran = desk.submit(&code, &fake).ends(1, "Apple refused it: ");
        assert_eq!((fake.writes().len(), ran.said.contains("presses Edit")), (writes, edit), "{}", ran.said);
        assert!(fake.submitted.borrow().is_empty());
        // Also where Apple doesn't show the mark.
        let fake = like(&before, APPLES[1]);
        fake.fault(&format!("PATCH {}", at.trim_start_matches("PATCH ")), 0, 9, Fault::Status(409));
        desk.submit(&code, &fake).ends(1, "Apple refused it: ");
    }
}

/// An in-app event beside the version. Whatever has to be done about it is the person's, and it is named.
#[test]
fn other_things_in_the_submission_are_named() {
    let desk = Desk::new();
    let (fake, code) = ready(&desk);
    let site = Site::new(fake, None);
    let ours = json!({ "version": version(&site.apple).id });
    post(&site, "/do/add-for-review", &ours);
    post(&site, "/practice/beside", &json!({ "name": "Winter\nweek" }));
    desk.submit(&code, &site.apple).ends(4, "submitted with it: in-app event Winter week.");
    post(&site, "/do/submit", &submission(&site));
    let sent = site.apple.store.borrow().clone();
    let again = || {
        let fake = Fake::new();
        fake.store.replace(sent.clone());
        Site::new(fake, None)
    };
    let event = |site: &Site| {
        let store = site.apple.store.borrow();
        json!({ "item": store.all("reviewSubmissionItems").find(|i| !i.linked("appEvent").is_empty()).unwrap().id })
    };

    // Only the event was rejected.
    let site = again();
    post(&site, "/practice/reject", &json!({ "beside": true }));
    desk.submit(&code, &site.apple)
        .ends(4, "rejected something else in its submission, so both wait: in-app event Winter week.");
    // The person takes it out and sends the rest themselves.
    post(&site, "/do/remove-item", &event(&site));
    post(&site, "/do/submit", &submission(&site));
    let ran = desk.run("submit", &site.apple).ends(0, "is WAITING_FOR_REVIEW at Apple");
    assert!(!ran.said.contains("In the same submission"), "it was taken out: {}", ran.said);

    // Only the version was rejected: the event goes along, and that is part of what is named.
    let site = again();
    post(&site, "/practice/reject", &json!({}));
    let ran = desk
        .run("submit", &site.apple)
        .ends(1, "With it goes what App Review accepted: in-app event Winter week");
    // The yes was for this event, not for another one.
    let rename = |name: &str| {
        let mut store = site.apple.store.borrow_mut();
        let event = store.things.iter_mut().find(|t| t.kind == "appEvents").unwrap();
        event.attributes.insert("referenceName".to_owned(), json!(name));
    };
    rename("Summer week");
    desk.submit(&ran.code_said(), &site.apple).ends(1, "The code is for something else");
    rename("Winter week");
    desk.submit(&ran.code_said(), &site.apple).ends(0, "Submitted: ");
    once(&site.apple, "");

    // Neither is accepted: the tool doesn't send what the person hasn't dealt with, nor what they mended.
    let site = again();
    for item in site.apple.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "reviewSubmissionItems")
    {
        item.attributes.insert("state".to_owned(), json!("REJECTED"));
    }
    for (kind, state) in [("appStoreVersions", "REJECTED"), ("reviewSubmissions", "UNRESOLVED_ISSUES")] {
        let mut store = site.apple.store.borrow_mut();
        for t in store
            .things
            .iter_mut()
            .filter(|t| t.kind == kind && t.app == "1001" && t.text("versionString") != "1.0")
        {
            t.attributes.insert(
                if kind == "reviewSubmissions" { "state" } else { "appVersionState" }.to_owned(),
                json!(state),
            );
        }
    }
    desk.run("submit", &site.apple).ends(4, "isn't accepted: in-app event Winter week. The person");
    post(&site, "/do/add-for-review", &event(&site));
    desk.run("submit", &site.apple).ends(4, "isn't accepted: in-app event Winter week. The person");
    assert_eq!(site.apple.writes(), Vec::<String>::new());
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

/// Item states that nobody knows, and a rejected version whose submission is gone.
#[test]
fn what_cant_be_told_is_the_persons() {
    let desk = Desk::new();
    let (before, code) = sent_back(&desk, &json!({}));
    let with = |kind: &str, status: &str| {
        let mut fake = copy(&before);
        fake.invented = Some("state");
        for t in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == kind) {
            t.attributes.insert("state".to_owned(), json!(status));
        }
        fake
    };
    for (kind, status, says) in [
        ("reviewSubmissionItems", "ON_MARS", "Apple shows ON_MARS for it"),
        ("reviewSubmissionItems", "ACCEPTED", "Apple shows ACCEPTED for it"),
        ("reviewSubmissions", "COMPLETE", "no submission that it could go back in"),
    ] {
        let fake = with(kind, status);
        desk.submit(&code, &fake).ends(4, says);
        assert_eq!(fake.writes(), Vec::<String>::new());
    }
}
