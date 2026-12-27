//! Who may do what, and what is kept without being sent.

use asc::api::Fake;
use asc::api::store::OURS;
use serde_json::{Value, json};

use super::{at, done, post, refused, site};

fn role(site: &asc::site::Site, role: &str) -> u16 {
    site.answer("POST", "/practice/role", &[], json!({ "role": role }).to_string().as_bytes()).0
}

#[test]
fn a_developer_looks_and_changes_nothing() {
    let site = site();
    assert_eq!(role(&site, "king"), 422);
    assert_eq!(role(&site, "developer"), 200);
    let app = format!("app/{OURS}");
    assert_eq!(at(&site, &app)["may"], false);
    assert_eq!(at(&site, "apps")["may"], false);
    let before = format!("{:?}", site.apple.store.borrow().things);
    for action in
        ["new-app", "texts", "age", "privacy-collects", "privacy-publish", "submit", "reply", "compliance"]
    {
        let (status, answer) = post(&site, action, &json!({ "app": OURS }));
        assert!(status == 403 && answer.to_string().contains("role"), "{action}: {status} {answer}");
    }
    let (status, _) = site.answer("POST", "/file/picture", &[], b"x");
    assert_eq!(status, 403);
    assert_eq!(format!("{:?}", site.apple.store.borrow().things), before);
    // A refusal is written down like any other.
    assert!(site.answer("GET", "/practice/log", &[], b"").1.to_string().contains("Your role"));
}

#[test]
fn only_an_admin_says_what_the_app_is_by_law() {
    let site = site();
    let app = format!("app/{OURS}");
    let said = |medical: Value| json!({ "app": OURS, "medical": medical });
    assert!(at(&site, &app)["compliance"].is_null());
    role(&site, "app-manager");
    let about = at(&site, &app);
    assert_eq!((&about["may"], &about["mayComply"]), (&json!(true), &json!(false)));
    assert_eq!(post(&site, "compliance", &said(json!(false))).0, 403);
    role(&site, "admin");
    refused(&site, "compliance", said(Value::Null), "Choose an answer");
    done(&site, "compliance", said(json!(true)));
    done(&site, "compliance", said(json!(false)));
    assert_eq!(at(&site, &app)["compliance"], false);
}

#[test]
fn a_saved_reply_is_no_reply() {
    let site = asc::site::Site::new(Fake::new(), None);
    let id = {
        let mut store = site.apple.store.borrow_mut();
        let about = json!({ "state": "UNRESOLVED_ISSUES", "platform": "IOS", "submittedDate": "2026-12-26T09:00:00Z" });
        let app = json!({ "app": asc::api::store::to("apps", OURS) });
        store.add(OURS, "reviewSubmissions", about, app)
    };
    let id = json!(id);
    let said = |text: &str| json!({ "submission": id, "text": text, "files": [] });
    let messages = format!("messages/{}", id.as_str().unwrap());
    let draft = || at(&site, &format!("app/{OURS}"))["submissions"][0]["draft"].clone();
    done(&site, "reply-draft", said("The account"));
    assert_eq!(draft(), "The account");
    assert_eq!(at(&site, &messages), json!([]), "nobody has it yet");
    done(&site, "reply", said("The account works again."));
    assert_eq!(draft(), "", "it was sent");
    assert_eq!(at(&site, &messages).as_array().unwrap().len(), 1);
    // Apple's API doesn't know of it.
    done(&site, "reply-draft", said("More"));
    let answer = site.apple.store.borrow().all("reviewSubmissions").next().unwrap().show("");
    assert!(
        answer.to_string().contains("UNRESOLVED") && !answer.to_string().contains("practiceDraft"),
        "{answer}"
    );
}
