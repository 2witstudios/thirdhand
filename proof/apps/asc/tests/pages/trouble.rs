//! What must hold whatever arrives: whole or nothing, never a stop, and every word in the log.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use asc::api::Fake;
use asc::server::{listen, serve};
use asc::site::Site;
use serde_json::{Value, json};

use crate::{at, done, refused, site, wanted};

#[test]
fn a_page_saves_everything_or_nothing() {
    let site = site();
    let id = done(&site, "new-app", wanted())["id"].as_str().unwrap().to_owned();
    let version = at(&site, &format!("app/{id}"))["versions"][0]["id"].clone();
    let good =
        json!({ "kind": "appStoreVersions", "id": version, "values": { "copyright": "2026 Example Ltd" } });
    for bad in [
        json!({ "kind": "appStoreVersions", "id": "gone", "values": {} }),
        json!({ "kind": "builds", "id": "gone", "values": {} }),
        json!({ "kind": "appStoreReviewDetails", "id": "", "version": "gone", "values": {} }),
        json!(3),
    ] {
        refused(&site, "texts", json!({ "changes": [good, bad] }), "");
    }
    done(&site, "texts", json!({ "changes": [good] }));
}

/// Nothing that arrives may stop the one thread that has the store.
#[test]
fn no_request_stops_it() {
    let site = site();
    let id = done(&site, "new-app", wanted())["id"].clone();
    let about = at(&site, &format!("app/{}", id.as_str().unwrap()));
    site.answer(
        "POST",
        "/practice/arrive",
        &[],
        json!({ "app": id, "platform": "IOS", "version": "1.0", "build": "1" }).to_string().as_bytes(),
    );
    let mut ids: Vec<Value> =
        site.apple.store.borrow().things.iter().filter(|t| t.app == id).map(|t| json!(t.id)).collect();
    ids.truncate(3);
    ids.extend([
        about["versions"][0]["id"].clone(),
        about["info"]["id"].clone(),
        Value::Null,
        json!("gone"),
        json!([1]),
        json!({ "a": 1 }),
    ]);
    ids.extend(site.apple.store.borrow().all("builds").map(|b| json!(b.id)));
    let actions = [
        "new-app",
        "texts",
        "category",
        "age",
        "privacy-collects",
        "privacy-types",
        "privacy-type",
        "privacy-publish",
        "encryption",
        "build",
        "remove-picture",
        "add-for-review",
        "submit",
        "remove-item",
        "edit-item",
        "remove-from-review",
        "reply",
        "nothing",
    ];
    let person =
        ["beside", "reject", "approve", "document-accepted", "arrive", "price", "run", "nothing", "log"];
    for one in &ids {
        let mut said = json!({ "changes": [{ "kind": one, "id": one, "values": one }, one], "args": [one], "answers": one });
        for name in [
            "app",
            "id",
            "info",
            "version",
            "build",
            "submission",
            "item",
            "type",
            "types",
            "purposes",
            "files",
            "text",
            "uses",
            "france",
            "collects",
            "name",
            "people",
        ] {
            said[name] = one.clone();
        }
        for body in [said, one.clone(), json!([one])] {
            let body = body.to_string();
            for (area, all) in [("do", &actions[..]), ("practice", &person[..])] {
                for action in all {
                    site.answer("POST", &format!("/{area}/{action}"), &[], body.as_bytes());
                    site.answer("GET", &format!("/{area}/{action}"), &[], body.as_bytes());
                }
            }
        }
    }
    for path in ["/", "", "/at", "/at/", "/at/app/", "/at/messages/x", "/file/picture", "/log/x"] {
        site.answer("GET", path, &[], b"\xff");
        site.answer("POST", path, &[], b"\xff");
    }
    at(&site, "apps");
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
    // None of these ends the server.
    for (line, body) in
        [("POST /log", "[]"), ("POST /log", "1"), ("GET /practice/run", ""), ("GET /practice/approve", "")]
    {
        send(line, body);
    }
    assert!(send("POST /practice/reject", "{}").contains("Nothing waits"));
    send("POST /do/new-app", "{}");
    send("POST /file/document?build=x&name=B%C3%BC+cher.pdf", "%PDF");
    let rows = std::fs::read_to_string(&log).unwrap();
    std::fs::remove_file(&log).unwrap();
    let mut rows: Vec<Value> = rows.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    // When it came is by the site's clock, not the page's.
    assert!(rows[0].as_object_mut().unwrap().remove("came").unwrap().as_u64() > Some(1));
    assert_eq!(
        rows[0],
        json!({ "at": 1, "app": "asc", "what": "changed", "control": "Name", "value": "Tasks" })
    );
    let refused: Vec<&Value> =
        rows[1..].iter().filter(|r| r["what"] == "refused").map(|r| &r["control"]).collect();
    assert_eq!(json!(refused), json!(["run", "approve", "reject", "new-app", "document"]));
    assert_eq!(rows.last().unwrap()["value"]["said"]["name"], "Bü cher.pdf");
}
