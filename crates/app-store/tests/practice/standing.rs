//! What `submit` makes of what Apple shows: a status nobody knows, drafts that don't show or hold other things.

use asc::api::store::OURS;
use asc::api::{Fake, Fault};
use asc::site::Site;
use serde_json::{Value, json};

use crate::bench::Desk;
use crate::client::{Client, yes};
use crate::racing::version;
use crate::submitting::{copy, once, post, ready, submission};

/// A lenient Apple may hold it in a forgotten draft as well.
#[test]
fn what_was_sent_counts_more_than_a_draft() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let fake = copy(&before);
    desk.submit(&code, &fake).ends(0, "Submitted: ");
    let sent = fake.store.borrow().all("reviewSubmissions").next().unwrap().clone();
    // The forgotten one comes first in the list.
    let mut older = sent.clone();
    older.id = "reviewSubmissions-0".to_owned();
    older.attributes.insert("state".to_owned(), json!("READY_FOR_REVIEW"));
    older.attributes.remove("submittedDate");
    fake.store.borrow_mut().things.insert(0, older);
    let version =
        fake.store.borrow().things.iter().find(|t| t.text("versionString") == "1.1").unwrap().id.clone();
    let of = json!({ "reviewSubmission": { "type": "reviewSubmissions", "id": "reviewSubmissions-0" },
        "appStoreVersion": { "type": "appStoreVersions", "id": version } });
    fake.store.borrow_mut().add(OURS, "reviewSubmissionItems", json!({ "state": "READY_FOR_REVIEW" }), of);
    desk.submit(&code, &fake).ends(0, &format!("Submission {}", sent.id));
}

/// Only a status that is known to come after review says that review is over.
#[test]
fn a_status_nobody_knows_is_never_done() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let with = |status: Value| {
        let mut fake = copy(&before);
        fake.invented = Some("appVersionState");
        for v in fake.store.borrow_mut().things.iter_mut().filter(|t| t.text("versionString") == "1.1") {
            v.attributes.insert("appVersionState".to_owned(), status.clone());
        }
        fake
    };
    for (status, says) in [
        (json!("ON_ITS_WAY_TO_MARS"), "ON_ITS_WAY_TO_MARS"),
        (json!(""), "no status"),
        (Value::Null, "no status"),
        (json!(7), "no status"),
    ] {
        for code in [None, Some(&code)] {
            let fake = with(status.clone());
            let ran = code.map_or_else(|| desk.run("submit", &fake), |c| desk.submit(c, &fake));
            let ran = ran.ends(4, "can't be told");
            assert!(ran.said.contains(says) && !ran.said.contains("submitted before"), "{}", ran.said);
            assert_eq!(fake.writes(), Vec::<String>::new());
        }
    }
    // The version is fine, and something beside it isn't, so it goes nowhere yet.
    desk.submit(&code, &with(json!("ACCEPTED"))).ends(4, "something else in its submission");
    for status in [
        "PENDING_APPLE_RELEASE",
        "PENDING_DEVELOPER_RELEASE",
        "PROCESSING_FOR_DISTRIBUTION",
        "READY_FOR_DISTRIBUTION",
        "REPLACED_WITH_NEW_VERSION",
    ] {
        desk.submit(&code, &with(json!(status)))
            .ends(0, &format!("is {status} at Apple. It was submitted before"));
    }
}

/// The version says that it is in a draft, and the draft doesn't show. Another one would be a second submission.
#[test]
fn a_draft_that_doesnt_show_isnt_made_again() {
    let desk = Desk::new();
    let (mut fake, code) = ready(&desk);
    fake.lenient = true;
    fake.fault("PATCH ", 0, 1, Fault::LostBefore);
    desk.submit(&code, &fake).ends(3, "the submission to App Review");
    let writes = fake.writes();
    let hide = |times| {
        for s in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "reviewSubmissions") {
            s.unseen = times;
        }
    };
    hide(1000);
    desk.submit(&code, &fake).ends(1, "Apple doesn't show the draft that this version is in");
    assert_eq!(fake.writes(), writes);
    hide(5);
    desk.submit(&code, &fake).ends(0, "Submitted: ");
    once(&fake, "");
}

#[test]
fn a_draft_with_other_things_is_the_persons() {
    let desk = Desk::new();
    let (before, code) = ready(&desk);
    let draft = |fake: &Fake| {
        let (app, about) = (
            json!({ "app": { "type": "apps", "id": OURS } }),
            json!({ "platform": "IOS", "state": "READY_FOR_REVIEW" }),
        );
        fake.store.borrow_mut().add(OURS, "reviewSubmissions", about, app)
    };
    let event = |fake: &Fake, draft: &str| {
        let of = json!({ "reviewSubmission": { "type": "reviewSubmissions", "id": draft } });
        fake.store.borrow_mut().add(
            OURS,
            "reviewSubmissionItems",
            json!({ "state": "READY_FOR_REVIEW" }),
            of,
        );
    };
    let fake = copy(&before);
    event(&fake, &draft(&fake));
    desk.submit(&code, &fake).ends(4, "a draft submission with other things in it");
    // An empty one is used, and one that gets something else in the meantime isn't sent.
    let fake = copy(&before);
    draft(&fake);
    desk.submit(&code, &fake).ends(0, "Submitted: ");
    assert_eq!(fake.writes().len(), 2);
    let fake = copy(&before);
    let id = draft(&fake);
    fake.fault("PATCH ", 0, 9, Fault::LostBefore);
    desk.submit(&code, &fake).ends(3, "the submission to App Review");
    event(&fake, &id);
    desk.submit(&code, &fake).ends(4, "which would be submitted with it");
    assert!(fake.submitted.borrow().is_empty());
}

/// What else goes out with the version is part of the question to the person.
#[test]
fn the_question_names_what_goes_with_it() {
    let desk = Desk::new();
    let site = Site::new(ready(&desk).0, None);
    let ours = json!({ "version": version(&site.apple).id });
    post(&site, "/do/add-for-review", &ours);
    post(&site, "/practice/beside", &json!({ "name": "Winter week" }));
    post(&site, "/do/submit", &submission(&site));
    post(&site, "/practice/reject", &json!({}));
    let mut client = Client::new(site.apple);
    let told = client.run(&desk, "submit", &mut yes).ends(0, "Submitted: ");
    assert!(told.asked.concat().contains("With it goes: \"in-app event Winter week\"."), "{:?}", told.asked);
}
