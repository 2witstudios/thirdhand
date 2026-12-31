//! What is about the whole account, and what can't be taken back.

use asc::api::store::OURS;
use serde_json::{Value, json};

use super::{at, done, post, refused, site};

#[test]
fn an_agreement_is_accepted_once_by_who_has_read_it() {
    let site = site();
    refused(&site, "agreement", json!({ "read": true }), "No agreement waits");
    site.answer("POST", "/practice/agreement-due", &[], b"{}");
    refused(&site, "agreement", json!({}), "have read it");
    site.answer("POST", "/practice/role", &[], br#"{ "role": "app-manager" }"#);
    assert_eq!(post(&site, "agreement", &json!({ "read": true })).0, 403);
    assert_eq!(at(&site, "account")["agreement"], true);
    site.answer("POST", "/practice/role", &[], br#"{ "role": "admin" }"#);
    done(&site, "agreement", json!({ "read": true }));
    assert_eq!(at(&site, "account")["agreement"], false);
}

#[test]
fn only_an_admin_lets_somebody_in() {
    let site = site();
    let dana = json!({ "name": "Dana Example", "email": "dana at example", "role": "Admin" });
    let all = post(&site, "access", &json!({ "role": "King" })).1;
    assert_eq!(all["errors"].as_array().unwrap().len(), 3, "all at once: {all}");
    site.answer("POST", "/practice/role", &[], br#"{ "role": "app-manager" }"#);
    assert_eq!((post(&site, "access", &dana).0, &at(&site, "account")["may"]), (403, &json!(false)));
    site.answer("POST", "/practice/role", &[], br#"{ "role": "admin" }"#);
    assert_eq!(at(&site, "account")["people"], json!([]));
    done(&site, "access", dana);
    assert_eq!(at(&site, "account")["people"], json!([{ "name": "Dana Example", "role": "Admin" }]));
}

#[test]
fn an_approved_version_waits_until_it_is_released() {
    let site = site();
    let versions = || at(&site, &format!("app/{OURS}"))["versions"].as_array().unwrap().clone();
    let state = |v: &Value| v["appVersionState"].as_str().unwrap().to_owned();
    let id = versions().last().unwrap()["id"].as_str().unwrap().to_owned();
    refused(&site, "release", json!({ "version": id }), "doesn't wait to be released");
    refused(&site, "release", json!({ "version": "none" }), "isn't there");
    let of = {
        let mut store = site.apple.store.borrow_mut();
        let to = asc::api::store::to;
        let about = json!({ "state": "WAITING_FOR_REVIEW", "platform": "IOS" });
        let of = store.add(OURS, "reviewSubmissions", about, json!({ "app": to("apps", OURS) }));
        let links = json!({ "reviewSubmission": to("reviewSubmissions", &of), "appStoreVersion": to("appStoreVersions", &id) });
        store.add(OURS, "reviewSubmissionItems", json!({ "state": "READY_FOR_REVIEW" }), links);
        of
    };
    assert_eq!(site.answer("POST", "/practice/approve", &[], br#"{ "waits": true }"#).0, 200);
    let store_has = |s: &str| versions().iter().filter(|v| state(v) == s).count();
    let before = store_has("READY_FOR_DISTRIBUTION");
    assert_eq!(store_has("PENDING_DEVELOPER_RELEASE"), 1, "{of}");
    done(&site, "release", json!({ "version": id }));
    assert_eq!((store_has("PENDING_DEVELOPER_RELEASE"), store_has("READY_FOR_DISTRIBUTION")), (0, 1));
    assert_eq!(store_has("REPLACED_WITH_NEW_VERSION"), before, "the one before made room");
}
