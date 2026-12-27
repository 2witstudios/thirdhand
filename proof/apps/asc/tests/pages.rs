//! What the site refuses, what it keeps, and that it writes down everything. How the pages look and behave in a
//! browser is `walk.py`'s part.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use asc::api::Fake;
use asc::api::store::{OURS, to};
use asc::server::{listen, serve};
use asc::site::Site;
use serde_json::{Value, json};

fn site() -> Site {
    Site::new(Fake::new(), None)
}

fn post(site: &Site, action: &str, said: &Value) -> (u16, Value) {
    site.answer("POST", &format!("/do/{action}"), &[], said.to_string().as_bytes())
}

#[track_caller]
fn done(site: &Site, action: &str, said: Value) -> Value {
    let (status, answer) = post(site, action, &said);
    assert_eq!(status, 200, "{action} {said}: {answer}");
    answer
}

/// Refused for this, and nothing has changed.
#[track_caller]
fn refused(site: &Site, action: &str, said: Value, words: &str) {
    let before = format!("{:?}", site.apple.store.borrow().things);
    let (status, answer) = post(site, action, &said);
    assert!(status == 422 && answer.to_string().contains(words), "{action} {said}: {status} {answer}");
    assert_eq!(format!("{:?}", site.apple.store.borrow().things), before, "{action} {said}");
}

fn at(site: &Site, path: &str) -> Value {
    let (status, answer) = site.answer("GET", &format!("/at/{path}"), &[], b"");
    assert_eq!(status, 200, "{path}");
    answer
}

fn wanted() -> Value {
    json!({ "platforms": ["IOS", "MAC_OS"], "name": "Tasks", "language": "de-DE", "bundle": "com.example.tasks",
        "sku": "tasks-1", "access": "limited", "people": ["Ada Example"] })
}

fn with(mut said: Value, name: &str, value: Value) -> Value {
    said[name] = value;
    said
}

#[test]
fn a_new_app_and_every_reason_against_one() {
    let site = site();
    for (field, value, words) in [
        ("platforms", json!([]), "at least one platform"),
        ("name", json!(" "), "Enter a name"),
        ("name", json!("A name that is one letter too long"), "30 characters"),
        ("name", json!("notes"), "Another app in your account"),
        ("name", json!("Calendar"), "Another developer"),
        ("language", json!(""), "primary language"),
        ("bundle", json!("com.example.notes"), "bundle ID"),
        ("bundle", json!("com.example.other"), "bundle ID"),
        ("sku", json!("a b"), "letters, digits"),
        ("sku", json!("com.example.notes"), "uses this SKU"),
        ("access", json!(""), "limited or full"),
        ("people", json!([]), "who may see"),
    ] {
        refused(&site, "new-app", with(wanted(), field, value), words);
    }
    let all = post(&site, "new-app", &json!({})).1;
    assert_eq!(all["errors"].as_array().unwrap().len(), 6, "all at once: {all}");
    site.answer("POST", "/practice/agreement-due", &[], b"{}");
    refused(&site, "new-app", wanted(), "agreement");
    site.answer("POST", "/practice/agreement-signed", &[], b"{}");
    let id = done(&site, "new-app", wanted())["id"].as_str().unwrap().to_owned();
    let app = at(&site, &format!("app/{id}"));
    assert_eq!(app["app"]["bundleId"], "com.example.tasks");
    assert_eq!(app["versions"].as_array().unwrap().len(), 2);
    assert_eq!(app["versions"][0]["languages"][0]["locale"], "de-DE");
    refused(&site, "new-app", with(wanted(), "name", json!("Other")), "bundle ID");
    // The API has it too.
    assert!(site.apple.store.borrow().all("apps").any(|a| a.id == id));
}

#[test]
fn privacy_answers_count_only_when_whole_and_published() {
    let site = site();
    let id = done(&site, "new-app", wanted())["id"].clone();
    let said = |more: Value| {
        let mut said = json!({ "app": id });
        said.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        said
    };
    let path = format!("app/{}", id.as_str().unwrap());
    assert!(at(&site, &path)["privacy"]["published"].is_null());
    refused(&site, "privacy-publish", said(json!({})), "Answer the questions first");
    refused(&site, "privacy-collects", said(json!({})), "Choose an answer");
    assert_eq!(done(&site, "privacy-collects", said(json!({ "collects": true })))["next"], "types");
    assert!(at(&site, &path)["privacy"]["collects"].is_null(), "nothing is said until the types are");
    refused(&site, "privacy-types", said(json!({ "types": [] })), "at least one type");
    done(&site, "privacy-types", said(json!({ "types": ["Email Address", "Crash Data"] })));
    refused(&site, "privacy-publish", said(json!({})), "Set up these types of data first: Crash Data, Email");
    let one = |kind: &str| {
        said(json!({ "type": kind, "purposes": ["Analytics"], "linked": false, "tracking": false }))
    };
    refused(&site, "privacy-type", one("Fitness"), "isn't chosen");
    refused(&site, "privacy-type", with(one("Crash Data"), "purposes", json!([])), "at least one purpose");
    refused(&site, "privacy-type", with(one("Crash Data"), "linked", Value::Null), "linked to the user");
    refused(&site, "privacy-type", with(one("Crash Data"), "tracking", Value::Null), "used for tracking");
    done(&site, "privacy-type", one("Crash Data"));
    done(&site, "privacy-type", one("Email Address"));
    refused(&site, "privacy-publish", said(json!({})), "privacy policy URL");
    let name = at(&site, &path)["info"]["names"][0]["id"].clone();
    let url = |url: &str| json!({ "changes": [{ "kind": "appInfoLocalizations", "id": name, "values": { "privacyPolicyUrl": url } }] });
    refused(&site, "texts", url("example"), "whole address");
    done(&site, "texts", url("https://example.com/privacy"));
    done(&site, "privacy-publish", said(json!({})));
    // Taking a type away keeps the other's answers, and is a change that isn't published yet.
    done(&site, "privacy-types", said(json!({ "types": ["Crash Data"] })));
    let now = at(&site, &path)["privacy"].clone();
    assert_eq!(now["types"]["Crash Data"]["purposes"][0], "Analytics");
    assert!(now["published"]["types"]["Email Address"].is_object());
}

#[test]
fn age_answers_come_all_together() {
    let site = site();
    let id = done(&site, "new-app", wanted())["id"].as_str().unwrap().to_owned();
    let about = at(&site, &format!("app/{id}"));
    let mut answers = json!({});
    for q in about["questions"]["age"].as_array().unwrap() {
        answers[q[0].as_str().unwrap()] = if q[1] == true { json!("NONE") } else { json!(false) };
    }
    let said = |answers: &Value| json!({ "id": about["info"]["age"]["id"], "answers": answers });
    refused(&site, "age", said(&with(answers.clone(), "gambling", Value::Null)), "Answer this question");
    refused(&site, "age", said(&with(answers.clone(), "contests", json!(false))), "Answer this question");
    refused(&site, "age", said(&with(answers.clone(), "weather", json!(false))), "no such question");
    done(&site, "age", said(&answers));
    assert_eq!(at(&site, &format!("app/{id}"))["info"]["age"]["contests"], "NONE");
    // What is on the store can't change without a new version.
    let live = at(&site, &format!("app/{OURS}"))["info"]["age"]["id"].clone();
    refused(&site, "age", json!({ "id": live, "answers": answers }), "can't be changed now");
}

#[test]
fn encryption_is_answered_once_and_a_document_waits() {
    let site = site();
    let build = |number: &str| {
        let about = json!({ "version": number, "processingState": "VALID", "usesNonExemptEncryption": null });
        let of = json!({ "app": to("apps", OURS), "preReleaseVersion": to("preReleaseVersions", "IOS 1.0") });
        site.apple.store.borrow_mut().add(OURS, "builds", about, of)
    };
    let (first, second, third) = (build("1"), build("2"), build("3"));
    refused(&site, "encryption", json!({ "build": first }), "Choose an answer");
    done(&site, "encryption", json!({ "build": first, "uses": "none" }));
    refused(&site, "encryption", json!({ "build": first, "uses": "own" }), "answered already");
    refused(&site, "encryption", json!({ "build": second, "uses": "standard" }), "France");
    done(&site, "encryption", json!({ "build": second, "uses": "standard", "france": false }));
    let next = done(&site, "encryption", json!({ "build": third, "uses": "both", "france": false }));
    assert_eq!(next["next"], "document");
    let file = |name: &str| {
        let query = [("build".to_owned(), third.clone()), ("name".to_owned(), name.to_owned())];
        site.answer("POST", "/file/document", &query, b"%PDF")
    };
    assert_eq!((file("a.txt").0, file("a.pdf").0), (422, 200));
    let mut store = site.apple.store.borrow_mut();
    let answers = [&first, &second, &third]
        .map(|b| store.find("builds", b).unwrap().attributes["usesNonExemptEncryption"].clone());
    assert_eq!(answers, [json!(false), json!(true), Value::Null]);
}

fn png(width: u32, height: u32, colour: u8) -> Vec<u8> {
    let head = [&width.to_be_bytes()[..], &height.to_be_bytes(), &[8, colour, 0, 0, 0]].concat();
    [b"\x89PNG\r\n\x1a\n", &13_u32.to_be_bytes()[..], b"IHDR", &head, &[0; 44]].concat()
}

#[test]
fn screenshots_keep_their_order_and_wrong_ones_are_refused() {
    let site = site();
    let id = done(&site, "new-app", wanted())["id"].as_str().unwrap().to_owned();
    let words =
        at(&site, &format!("app/{id}"))["versions"][0]["languages"][0]["id"].as_str().unwrap().to_owned();
    let send = |words: &str, name: &str, bytes: &[u8]| {
        let query = [("language", words), ("slot", "IPAD_13_PROFILE"), ("name", name)];
        let query = query.map(|(n, v)| (n.to_owned(), v.to_owned()));
        site.answer("POST", "/file/picture", &query, bytes)
    };
    for (bytes, why) in [
        (png(1290, 2796, 2), "2064 × 2752"),
        (png(2064, 2752, 6), "alpha"),
        (b"GIF89a".to_vec(), "only PNG and JPEG"),
        (Vec::new(), "is empty"),
    ] {
        let (status, answer) = send(&words, "a.png", &bytes);
        assert!(status == 422 && answer.to_string().contains(why), "{answer}");
    }
    let names: Vec<String> = (0..10).map(|n| format!("{}.png", 9 - n)).collect();
    for name in &names {
        assert_eq!(send(&words, name, &png(2752, 2064, 2)).0, 200);
    }
    assert!(send(&words, "11.png", &png(2064, 2752, 2)).1.to_string().contains("10 screenshots at most"));
    let there = at(&site, &format!("pictures/{words}"));
    let there: Vec<&Value> = there[1]["pictures"].as_array().unwrap().iter().map(|p| &p["name"]).collect();
    assert_eq!(json!(there), json!(names));
    // The version on the store is closed.
    let live =
        at(&site, &format!("app/{OURS}"))["versions"][0]["languages"][0]["id"].as_str().unwrap().to_owned();
    assert!(send(&live, "a.png", &png(2064, 2752, 2)).1.to_string().contains("in this status"));
}

#[test]
fn review_names_everything_that_is_missing() {
    let site = site();
    let id = done(&site, "new-app", wanted())["id"].as_str().unwrap().to_owned();
    let version = at(&site, &format!("app/{id}"))["versions"][0]["id"].clone();
    let all = post(&site, "add-for-review", &json!({ "version": version })).1.to_string();
    for words in [
        "a description",
        "keywords",
        "a support URL",
        "screenshot",
        "copyright",
        "Choose a build",
        "contact",
        "answers aren't published",
        "primary category",
        "age rating",
        "content rights",
        "privacy policy",
        "no price",
        "no countries",
    ] {
        assert!(all.contains(words), "{words} in {all}");
    }
    refused(&site, "submit", json!({ "submission": "none" }), "isn't there any more");
    let live = at(&site, &format!("app/{OURS}"))["versions"][0]["id"].clone();
    refused(
        &site,
        "texts",
        json!({ "changes": [{ "kind": "appStoreVersions", "id": live, "values": { "copyright": "x" } }] }),
        "can't be changed now",
    );
    refused(
        &site,
        "texts",
        json!({ "changes": [{ "kind": "appStoreVersions", "id": version, "values": { "appVersionState": "x" } }] }),
        "can't be changed here",
    );
}

#[test]
fn signed_out_nothing_works_until_the_person_is_back() {
    let site = site();
    site.answer("POST", "/practice/sign-out", &[], b"{}");
    assert_eq!(site.answer("GET", "/at/apps", &[], b"").0, 401);
    assert_eq!(post(&site, "new-app", &wanted()).0, 401);
    site.answer("POST", "/practice/sign-in", &[], b"{}");
    done(&site, "new-app", wanted());
}

/// The pages over a real connection, and all they say in the log.
#[test]
fn it_is_served_on_this_computer_and_writes_down_what_it_was_told() {
    let log = std::env::temp_dir().join(format!("asc-log-{}", std::process::id()));
    let listener = listen(0).unwrap();
    let address = listener.local_addr().unwrap();
    assert!(address.ip().is_loopback());
    let file = std::fs::File::create(&log).unwrap();
    std::thread::spawn(move || serve(&Site::new(Fake::new(), Some(file)), listener, Duration::ZERO));
    let send = |line: &str, body: &str| {
        let mut to = TcpStream::connect(address).unwrap();
        write!(to, "{line} HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut all = String::new();
        to.read_to_string(&mut all).unwrap();
        all
    };
    // A browser opens connections that it doesn't use yet. They hold nobody up.
    let _idle = TcpStream::connect(address).unwrap();
    let page = send("GET /apps/1001/privacy", "");
    assert!(page.contains("200") && page.contains("isn't Apple's site"));
    for script in page.split("src=\"").skip(1).map(|s| s.split('"').next().unwrap()) {
        assert!(send(&format!("GET {script}"), "").contains("'use strict'"), "{script}");
    }
    assert!(send("GET /page/../secret", "").starts_with("HTTP/1.1 404"));
    assert!(send("GET /at/apps", "").contains("com.example.notes"));
    send("POST /log", r#"{"at":1,"what":"changed","control":"Name","value":"Tasks"}"#);
    send("POST /do/new-app", "{}");
    send("POST /file/document?build=x&name=B%C3%BC+cher.pdf", "%PDF");
    let rows = std::fs::read_to_string(&log).unwrap();
    std::fs::remove_file(&log).unwrap();
    let rows: Vec<Value> = rows.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(
        rows[0],
        json!({ "at": 1, "app": "asc", "what": "changed", "control": "Name", "value": "Tasks" })
    );
    assert_eq!((&rows[1]["what"], &rows[1]["control"]), (&json!("refused"), &json!("new-app")));
    assert_eq!(rows[2]["value"]["said"]["name"], "Bü cher.pdf");
}
