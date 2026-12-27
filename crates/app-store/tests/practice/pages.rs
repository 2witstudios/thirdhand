//! The tool and the website route on one account: what one does, the other sees.

use asc::api::store::OURS;
use asc::site::Site;
use serde_json::{Value, json};

use crate::bench::{Desk, apple};

fn post(site: &Site, path: &str, said: &Value) -> (u16, Value) {
    site.answer("POST", path, &[], said.to_string().as_bytes())
}

fn app(site: &Site) -> Value {
    site.answer("GET", &format!("/at/app/{OURS}"), &[], b"").1
}

/// Page after page, the way a version goes: filled in by the tool, finished and submitted on the website.
#[test]
fn a_version_goes_from_the_brief_through_a_rejection_to_the_store() {
    let (desk, site) = (Desk::new(), Site::new(apple(), None));
    desk.run("fill", &site.apple).ends(0, "read back from Apple");
    let version = app(&site)["versions"][1].clone();
    assert_eq!(version["languages"][0]["whatsNew"], "Faster search.");
    assert_eq!(version["build"]["version"], "57");
    assert!(!app(&site).to_string().contains("correct-horse"), "the demo password is shown");

    // A change on the website is a difference to the tool.
    let words = &version["languages"][0]["id"];
    let change = json!({ "changes": [{ "kind": "appStoreVersionLocalizations", "id": words,
        "values": { "description": "Someone typed this." } }] });
    assert_eq!(post(&site, "/do/texts", &change).0, 200);
    desk.run("compare", &site.apple).ends(1, "Someone typed this.");
    desk.run("fill", &site.apple).ends(0, "read back from Apple");

    let add = json!({ "version": version["id"] });
    let (status, answer) = post(&site, "/do/add-for-review", &add);
    assert_eq!(status, 200, "{answer}");
    let submission = json!({ "submission": answer["submission"] });
    assert_eq!(post(&site, "/do/submit", &submission).0, 200);
    assert_eq!(post(&site, "/do/submit", &submission).0, 422, "only once");
    let name = json!({ "changes": [{ "kind": "appInfoLocalizations", "id": app(&site)["info"]["names"][0]["id"],
        "values": { "subtitle": "Changed meanwhile" } }] });
    assert_eq!(post(&site, "/do/texts", &name).0, 422, "the app's details are in review too");
    let locked = desk.with("Faster search.", "Better search.");
    let ran = locked.run("fill", &site.apple);
    assert!(ran.code != 0 && ran.said.contains("WAITING_FOR_REVIEW"), "{}", ran.said);

    assert_eq!(post(&site, "/practice/reject", &json!({})).0, 200);
    let messages = format!("/at/messages/{}", answer["submission"].as_str().unwrap());
    let thread = site.answer("GET", &messages, &[], b"").1;
    assert!(thread[0]["text"].as_str().unwrap().contains("Guideline 2.3.3"));
    locked.run("fill", &site.apple).ends(0, "read back from Apple");
    let reply =
        json!({ "submission": answer["submission"], "text": "The account works again.", "files": [] });
    assert_eq!(post(&site, "/do/reply", &reply).0, 200);
    assert_eq!(post(&site, "/do/submit", &submission).0, 422, "what was rejected is still open");
    assert_eq!(post(&site, "/do/add-for-review", &add).0, 200);
    assert_eq!(post(&site, "/do/submit", &submission).0, 200);
    assert_eq!(post(&site, "/do/reply", &reply).0, 422, "a reply only until it is sent again");
    post(&site, "/practice/approve", &json!({}));
    assert_eq!(app(&site)["versions"][1]["appVersionState"], "READY_FOR_DISTRIBUTION");
    assert_eq!(
        app(&site)["info"]["names"][0]["subtitle"],
        "Write it down",
        "the new details are on the store"
    );
    assert_eq!(post(&site, "/do/texts", &name).0, 422, "and closed");
    // And the next version can begin.
    let next = locked.with("version = \"1.1\"", "version = \"1.2\"").with("Better search.", "Faster still.");
    let ran = next.run("fill", &site.apple).ends(1, "1 to wait for");
    assert!(ran.said.contains("build 57 of 1.2 isn't at Apple yet"), "{}", ran.said);
    assert_eq!(app(&site)["versions"][2]["appVersionState"], "PREPARE_FOR_SUBMISSION");
    let drafts = site.apple.store.borrow().all("reviewSubmissions").count();
    assert_eq!(post(&site, "/do/add-for-review", &add).0, 422);
    assert_eq!(site.apple.store.borrow().all("reviewSubmissions").count(), drafts, "no empty draft is left");
}

/// The app itself was at fault: a reply on the website, a new build, and the tool sends it again.
#[test]
fn a_rejected_build_is_answered_replaced_and_sent_again() {
    let (desk, site) = (Desk::new(), Site::new(apple(), None));
    let person = |path: &str, said: Value| {
        let (status, answer) = post(&site, path, &said);
        assert_eq!(status, 200, "{path}: {answer}");
    };
    desk.run("fill", &site.apple).ends(0, "");
    let code = desk.run("submit", &site.apple).ends(1, "").code_said();
    desk.submit(&code, &site.apple).ends(0, "Submitted: ");
    desk.run("status", &site.apple).ends(0, "version WAITING_FOR_REVIEW");
    person("/practice/reject", json!({ "text": "Guideline 2.1. The app crashed when we tapped New Note." }));
    desk.run("status", &site.apple).ends(4, "version REJECTED, submission UNRESOLVED_ISSUES");

    let submission = app(&site)["submissions"][0]["id"].clone();
    person(
        "/do/reply",
        json!({ "submission": submission, "text": "Build 58 mends the crash.", "files": [] }),
    );
    person("/practice/arrive", json!({ "app": OURS, "platform": "IOS", "version": "1.1", "build": "58" }));
    let desk = desk.with("build = \"57\"", "build = \"58\"");
    desk.run("submit", &site.apple).ends(1, "differs build");
    desk.run("fill", &site.apple).ends(0, "read back from Apple");
    let ran = desk.run("submit", &site.apple).ends(1, "1.1 build 58");
    desk.submit(&ran.code_said(), &site.apple).ends(0, "1.1 build 58 is WAITING_FOR_REVIEW");
    desk.run("status", &site.apple).ends(0, "build 58: version WAITING_FOR_REVIEW");
    assert_eq!(site.apple.submitted.borrow().len(), 2);

    person("/practice/approve", json!({}));
    desk.run("status", &site.apple).ends(0, "version READY_FOR_DISTRIBUTION");
    desk.run("submit", &site.apple).ends(0, "It was submitted before");
    assert_eq!(app(&site)["submissions"][0]["items"][0]["state"], "APPROVED");
}
