//! How rules arrive, and what isn't one.
#![allow(clippy::unwrap_used)]

use engine::rules::{Caller, Rule, Where};
use hands::Site;
use serde_json::{Value, json};

/// One rule, in the layer of a caller of whom nothing else is said.
fn read(rule: Value) -> Result<Rule, String> {
    let kept = rule["answer"] == "allow";
    let layer = json!({"who": "machine", "name": "m", "level": "ask", "rules": if kept { json!([]) } else { json!([rule]) }});
    let caller =
        Caller::read(&json!({"layers": [layer], "kept": if kept { json!([rule]) } else { json!([]) }}))?;
    let layered = caller.layers.into_iter().flat_map(|l| l.rules);
    Ok(caller.kept.into_iter().chain(layered).next().unwrap())
}

#[test]
fn what_a_call_says() {
    let caller = Caller::read(&json!({
        "agent": "ag-1a2b3c4d", "name": "Release notes", "machine": "studio", "job": "turn-1",
        "layers": [
            {"who": "machine", "name": "studio", "level": "ask", "rules": [
                {"id": "cr-7k2m", "site": "bank.example", "answer": "never"}]},
            {"who": "role", "name": "release", "level": "full", "rules": [
                {"id": "release/1", "site": "*", "answer": "never"},
                {"id": "release/3", "what": "publish", "answer": "ask"}]}
        ],
        "kept": [{"id": "cr-9x4p", "what": "publish", "site": "github.com", "answer": "allow",
            "until": "2026-12-31T18:00:00Z", "times": 1}]
    }))
    .unwrap();
    assert_eq!((caller.name.as_str(), caller.layers.len()), ("Release notes", 2));
    assert_eq!(caller.layers[1].rules[0].place, Some(Where::AnySite));
    assert_eq!(caller.kept[0].until, Some(1_798_740_000));
    assert_eq!(caller.kept[0].place, Some(Where::Site(Site::Host("github.com".into()))));
    assert!(caller.job.unwrap().contains("ag-1a2b3c4d"));
}

#[test]
fn what_cannot_be_read_refuses_the_call() {
    let layer = json!({"who": "machine", "name": "studio", "level": "ask", "rules": []});
    let with = |key: &str, value: Value| {
        let mut layer = layer.clone();
        layer[key] = value;
        json!({"layers": [layer]})
    };
    assert!(Caller::read(&json!({"layers": [layer]})).is_ok());
    let lent = with("rules", json!([{"id": "a", "what": "pay", "answer": "allow", "times": 1}]));
    assert_eq!(Caller::read(&lent).unwrap().layers[0].rules[0].times, Some(1));
    for bad in [
        json!(null),
        json!({}),
        json!({"layers": []}),
        json!({"trust": "ask"}),
        with("level", json!("off")),
        with("level", json!("Full")),
        with("who", json!("child")),
        with("within", json!("full")),
        with("rules", json!({})),
        with(
            "rules",
            json!([{"id": "a", "what": "send", "answer": "allow", "exactly": "x", "control": "y"}]),
        ),
        json!({"layers": [layer, {"who": "role", "name": "r", "level": "full", "rules": [
            {"id": "a", "what": "send", "answer": "allow", "times": 1}]}]}),
        with("rules", json!([{"id": "a", "answer": "never"}])),
        json!({"layers": [layer], "kept": [{"id": "a", "what": "send", "answer": "never"}]}),
        json!({"layers": [layer], "kept": "none"}),
        json!({"layers": [layer, layer]}),
        json!({"layers": [with("who", json!("role"))["layers"][0]]}),
        json!({"layers": [layer], "within": "full"}),
        json!({"layers": [layer], "rules": []}),
        json!({"layers": [layer], "job": "turn-1"}),
        json!({"layers": [layer], "job": "turn-1", "machine": "studio"}),
        json!({"layers": [layer], "name": 7}),
    ] {
        assert!(Caller::read(&bad).is_err(), "{bad}");
    }
    let sound = json!({"id": "a", "answer": "allow", "what": "send", "site": "github.com"});
    assert!(read(sound.clone()).is_ok());
    let mut long = sound.clone();
    long["control"] = json!("Send");
    long["exactly"] = json!("é".repeat(1000));
    assert!(read(long).is_ok());
    for (key, value) in [
        ("id", json!("")),
        ("answer", json!("Allow")),
        ("what", json!("post")),
        ("app", json!("test.app")),
        ("site", json!("GitHub.com")),
        ("site", json!("https://github.com")),
        ("site", json!("github.com/")),
        ("site", json!("gіthub.com")),
        ("site", json!("*.com")),
        ("site", json!("*.co.uk")),
        ("site", json!("*.github.io")),
        ("site", json!("*.2.3.4")),
        ("site", json!("*example.com")),
        ("site", json!("a.*.example.com")),
        ("control", json!("…")),
        ("control", json!("\u{200b}")),
        ("until", json!("2026-12-31")),
        ("until", json!("2026-02-30T00:00:00Z")),
        ("until", json!("2026-12-31T18:00:00+01:00")),
        ("until", json!(1_798_740_000)),
        ("times", json!(-1)),
        ("times", json!("1")),
        ("who", json!("release")),
        ("control", json!("Send")),
        ("exactly", json!("Send, to Ana")),
    ] {
        let mut bad = sound.clone();
        bad[key] = value;
        assert!(read(bad.clone()).is_err(), "{bad}");
    }
    assert!(read(json!({"id": "a", "answer": "allow", "what": "unclear", "control": "x"})).is_err());
    assert!(read(json!({"id": "a", "answer": "allow", "site": "a.example", "control": "x"})).is_err());
    let mut long =
        json!({"id": "a", "answer": "allow", "what": "send", "site": "a.example", "control": "Send"});
    long["exactly"] = json!("é".repeat(1001));
    assert!(read(long).is_err());
    let button = |answer: &str, more: Value| {
        let mut rule = json!({"id": "a", "answer": answer, "site": "a.example", "control": "Send"});
        rule.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        read(rule).is_ok()
    };
    for answer in ["never", "ask"] {
        assert!(button(answer, json!({})) && button(answer, json!({"what": "send"})));
        assert!(!button(answer, json!({"what": "send", "exactly": "Send, to Ana"})));
    }
    assert!(!button("allow", json!({"exactly": "Send, to Ana"})));
    assert!(button("allow", json!({"what": "unclear", "exactly": "Send, to Ana"})));
    assert!(read(json!({"id": "a", "answer": "never", "site": "*.example.com"})).is_ok());
}

#[test]
fn dates() {
    for (date, seconds) in [
        ("1970-01-01T00:00:00Z", Some(0)),
        ("2000-02-29T00:00:01Z", Some(951_782_401)),
        ("2026-12-31T18:00:00.999Z", Some(1_798_740_000)),
        ("2100-02-29T00:00:00Z", None),
        ("2026-13-01T00:00:00Z", None),
        ("2026-00-01T00:00:00Z", None),
        ("2026-12-31T24:00:00Z", None),
        ("+026-12-31T18:00:00Z", None),
        ("2026-12-31T18:00:00.Z", None),
    ] {
        let rule = json!({"id": "a", "answer": "allow", "what": "send", "until": date});
        assert_eq!(read(rule).ok().and_then(|r| r.until), seconds, "{date}");
    }
}

/// Nobody is left to believe that they allowed every file.
#[test]
fn a_file_for_a_website_is_allowed_by_folder_and_website_only() {
    let kept = |rule: Value| {
        let layer = json!({"who": "machine", "name": "studio", "level": "ask", "rules": []});
        let mut whole = json!({"id": "a", "what": "upload", "answer": "allow"});
        whole.as_object_mut().unwrap().extend(rule.as_object().unwrap().clone());
        Caller::read(&json!({"layers": [layer], "kept": [whole]}))
    };
    let folder = json!({"folder": "C:\\made-up\\"}).to_string();
    let open = |place: &str, name: &str, exactly: &str| {
        kept(json!({place: name, "control": "Open", "exactly": exactly}))
    };
    assert!(open("site", "shop.example.org", &folder).is_ok());
    // What "always" to a button of a page makes.
    assert!(open("site", "shop.example.org", "[[\"button\",\"Upload\"]]").is_ok());
    let odd = json!({"folder": "C:\\made-up\\", "more": 1}).to_string();
    let bare = json!({"folder": "C:\\made-up"}).to_string();
    for bad in [
        kept(json!({})),
        kept(json!({"site": "shop.example.org"})),
        kept(json!({"app": "*"})),
        open("site", "*", &folder),
        open("site", "*.example.org", &folder),
        open("app", "browser", &folder),
        open("site", "shop.example.org", &odd),
        open("site", "shop.example.org", &bare),
        open("site", "shop.example.org", "{}"),
        open("site", "shop.example.org", "any"),
    ] {
        let why = bad.unwrap_err();
        assert!(why.contains("For one folder and one website, put a rule in `kept`"), "{why}");
    }
    let never = json!({"layers": [{"who": "machine", "name": "studio", "level": "full",
        "rules": [{"id": "a", "what": "upload", "answer": "never"}]}]});
    assert!(Caller::read(&never).is_ok());
}
