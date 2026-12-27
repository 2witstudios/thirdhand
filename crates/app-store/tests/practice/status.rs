//! Apple's status in one line, which a watcher compares with the last one.

use asc::api::{Fake, Fault};
use asc::site::Site;
use serde_json::json;

use crate::bench::{Desk, apple};
use crate::racing::version;
use crate::submitting::{copy, post, ready, submission};

/// The line, which is all it says.
#[track_caller]
fn line(desk: &Desk, fake: &Fake, ends: u8) -> String {
    let before = fake.writes();
    // The key is all it needs: no pictures, no demo account.
    let ran = desk.run_with("status", fake, &|name| (name == "ASC_KEY").then(asc::api::key));
    assert_eq!((ran.code, ran.said.lines().count()), (ends, 1), "{}", ran.said);
    assert_eq!(fake.writes(), before);
    ran.said.trim_end().to_owned()
}

#[test]
fn a_version_from_the_draft_to_the_store() {
    let desk = Desk::new();
    let (fake, code) = ready(&desk);
    std::fs::remove_file(desk.dir.join("one.png")).unwrap();
    let site = Site::new(fake, None);
    let is = |ends, rest: &str| {
        assert_eq!(line(&desk, &site.apple, ends), format!("com.example.notes 1.1 build 57: {rest}"));
    };
    is(0, "version PREPARE_FOR_SUBMISSION, submission NONE, sent NONE, rejected NONE");
    post(&site, "/do/add-for-review", &json!({ "version": version(&site.apple).id }));
    post(&site, "/practice/beside", &json!({ "name": "Winter\nweek" }));
    is(0, "version READY_FOR_REVIEW, submission READY_FOR_REVIEW, sent NONE, rejected NONE");
    post(&site, "/do/submit", &submission(&site));
    is(
        0,
        "version WAITING_FOR_REVIEW, submission WAITING_FOR_REVIEW, sent 2026-12-26T09:00:00Z, rejected NONE",
    );
    let sent = site.apple.store.borrow().clone();
    post(&site, "/practice/reject", &json!({ "beside": true }));
    is(
        4,
        "version ACCEPTED, submission UNRESOLVED_ISSUES, sent 2026-12-26T09:00:00Z, rejected in-app event Winter week",
    );
    site.apple.store.replace(sent);
    post(&site, "/practice/reject", &json!({ "texts": true }));
    is(
        4,
        "version METADATA_REJECTED, submission UNRESOLVED_ISSUES, sent 2026-12-26T09:00:00Z, rejected version 1.1",
    );
    // Marked, and not sent yet: still somebody's.
    post(&site, "/do/add-for-review", &json!({ "version": version(&site.apple).id }));
    is(4, "version READY_FOR_REVIEW, submission UNRESOLVED_ISSUES, sent 2026-12-26T09:00:00Z, rejected NONE");
    post(&site, "/do/submit", &submission(&site));
    is(
        0,
        "version WAITING_FOR_REVIEW, submission WAITING_FOR_REVIEW, sent 2026-12-26T10:00:00Z, rejected NONE",
    );
    post(&site, "/practice/approve", &json!({}));
    is(0, "version READY_FOR_DISTRIBUTION, submission NONE, sent NONE, rejected NONE");
    assert!(!code.is_empty());
}

#[test]
fn what_somebody_has_to_do_and_what_nobody_knows() {
    let desk = Desk::new();
    let (before, _) = ready(&desk);
    for (status, ends) in [
        ("REJECTED", 4),
        ("INVALID_BINARY", 4),
        ("WAITING_FOR_EXPORT_COMPLIANCE", 4),
        ("PENDING_DEVELOPER_RELEASE", 4),
        ("ON_MARS", 4),
        ("", 4),
        ("PENDING_APPLE_RELEASE", 0),
        ("IN_REVIEW", 0),
    ] {
        let mut fake = copy(&before);
        fake.invented = Some("appVersionState");
        for v in fake.store.borrow_mut().things.iter_mut().filter(|t| t.text("versionString") == "1.1") {
            v.attributes.insert("appVersionState".to_owned(), json!(status));
        }
        let said = line(&desk, &fake, ends);
        assert!(
            said.contains(&format!("version {}", if status.is_empty() { "NONE" } else { status })),
            "{said}"
        );
    }
    // On their way out, which takes Apple a moment.
    for status in ["CANCELING", "COMPLETING"] {
        let site = Site::new(copy(&before), None);
        post(&site, "/do/add-for-review", &json!({ "version": version(&site.apple).id }));
        for s in site.apple.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "reviewSubmissions") {
            s.attributes.insert("state".to_owned(), json!(status));
        }
        assert!(line(&desk, &site.apple, 0).contains(&format!("submission {status}")));
    }
    assert!(line(&desk, &apple(), 4).ends_with("com.example.notes 1.1: Apple has no such version"));
}

/// Not read is no news, and is never taken for a status.
#[test]
fn trouble_is_one_line_too() {
    let desk = Desk::new();
    let (before, _) = ready(&desk);
    for (fault, ends) in [
        (Fault::NotSent, 3),
        (Fault::Status(503), 3),
        (Fault::Status(429), 3),
        (Fault::Status(401), 4),
        (Fault::Status(403), 4),
        (Fault::Agreement, 4),
    ] {
        for at in ["/v1/apps?", "/reviewSubmissions", "/build"] {
            let fake = copy(&before);
            fake.fault(at, 0, 99, fault);
            let said = line(&desk, &fake, ends);
            assert!(said.starts_with("com.example.notes 1.1: not read. "), "{said}");
        }
    }
}
