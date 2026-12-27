//! What the prototypes promised every MCP client, and the parts of the protocol a client can get wrong.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::{Desk, has, read};
use engine::{Engine, Limits};
use hands::fake::{Fake, apps};
use serde_json::{Value, json};

const VERSIONS: [&str; 5] = ["2026-07-28", "2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// PurePoint#791 has these letter by letter: it holds what names the extension to the level a person chose.
fn can() -> Value {
    json!({"tools": {}, "extensions": {"dev.purepoint/computer-use": {}}})
}

fn form() -> Desk {
    Desk::new(vec![apps::form(1)])
}

fn code(answer: &Value) -> i64 {
    answer["error"]["code"].as_i64().unwrap_or_else(|| panic!("no error: {answer}"))
}

#[test]
fn it_describes_itself_statelessly() {
    let mut c = form().client();
    let d = c.ask("server/discover", json!({}))["result"].clone();
    assert_eq!((&d["resultType"], &d["supportedVersions"]), (&json!("complete"), &json!(VERSIONS)));
    assert!(d["ttlMs"].as_u64() > Some(0) && d["cacheScope"] == "public", "{d}");
    assert_eq!(d["capabilities"], can());
    assert_eq!(d["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "thirdhand");
    has(d["instructions"].as_str().unwrap(), "`look`");
    has(d["instructions"].as_str().unwrap(), "NOT CONFIRMED");
}

#[test]
fn it_lists_its_two_tools() {
    let mut c = form().client();
    let r = c.ask("tools/list", json!({}))["result"].clone();
    let names: Vec<&str> =
        r["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["look", "act"]);
    assert_eq!((&r["resultType"], &r["cacheScope"]), (&json!("complete"), &json!("public")));
    // Every kind of step it offers is one the engine knows.
    let step = &r["tools"][1]["inputSchema"]["properties"]["steps"]["items"]["properties"];
    for verb in step["do"]["enum"].as_array().unwrap() {
        let target = if verb == "press" { "cmd+s" } else { "File > Save" };
        let steps = json!([{"do": verb, "target": target, "text": "x", "risky": false}]);
        assert!(engine::step::parse(&steps).is_ok(), "{verb}");
    }
}

#[test]
fn it_refuses_an_unknown_version_and_names_the_ones_it_knows() {
    let mut c = form().client();
    let meta = |v: Value| {
        json!({"_meta": {"io.modelcontextprotocol/protocolVersion": v,
            "io.modelcontextprotocol/clientCapabilities": {}}})
    };
    for version in [json!("1900-01-01"), json!("2025-11-25"), json!(3)] {
        let id = c.plain("tools/list", meta(version.clone()));
        let r = c.answer(id);
        assert_eq!((code(&r), &r["error"]["data"]["requested"]), (-32022, &version));
        assert_eq!(r["error"]["data"]["supported"], json!(VERSIONS));
    }
    // Whoever speaks it has to speak all of it.
    let id =
        c.plain("tools/list", json!({"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}}));
    assert_eq!(code(&c.answer(id)), -32602);
}

#[test]
fn it_refuses_an_unknown_tool_and_an_unknown_method() {
    let mut c = form().client();
    assert_eq!(code(&c.ask("tools/call", json!({"name": "nope"}))), -32602);
    assert_eq!(code(&c.ask("tools/call", json!({}))), -32602);
    for method in ["resources/list", "thirdhand/quit", "stop"] {
        assert_eq!(code(&c.ask(method, json!({}))), -32601);
    }
}

#[test]
fn it_still_serves_clients_that_begin_with_initialize() {
    let desk = form();
    for (asks, gets) in VERSIONS[1..].iter().map(|v| (*v, *v)).chain([("1999-01-01", "2025-11-25")]) {
        let mut c = desk.client();
        let hello = json!({"protocolVersion": asks, "capabilities": {}, "clientInfo": {"name": "old", "version": "0"}});
        let id = c.plain("initialize", hello);
        let r = c.answer(id)["result"].clone();
        assert_eq!((&r["protocolVersion"], &r["capabilities"]), (&json!(gets), &can()));
        assert!(r.get("resultType").is_none() && r["serverInfo"]["name"] == "thirdhand", "{r}");
        c.raw(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        let id = c.plain("tools/list", json!({}));
        assert_eq!(c.answer(id)["result"]["tools"].as_array().unwrap().len(), 2);
        let id = c.plain("tools/call", json!({"name": "look", "arguments": {}}));
        let r = c.answer(id);
        assert!(r["result"].get("resultType").is_none() && read(&r).0, "{r}");
    }
}

#[test]
fn it_wants_to_know_which_protocol_is_spoken() {
    let mut c = form().client();
    for method in ["tools/list", "tools/call", "server/discover"] {
        let id = c.plain(method, json!({"name": "look"}));
        assert_eq!(code(&c.answer(id)), -32602);
    }
    let id = c.plain("ping", json!({}));
    assert_eq!(c.answer(id)["result"], json!({}));
}

#[test]
fn a_line_that_makes_no_sense_ends_nothing() {
    let mut c = form().client();
    for (line, want) in [
        ("{", -32700),
        ("\u{feff}", -32700),
        ("7", -32600),
        ("[]", -32600),
        (r#"{"jsonrpc":"2.0","id":1}"#, -32600),
        (r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#, -32600),
        (r#"{"jsonrpc":"2.0","id":{"a":1},"method":"ping"}"#, -32600),
    ] {
        c.raw(line);
        assert_eq!(code(&c.any(common::LONG).unwrap()), want, "{line}");
    }
    // Nothing to answer.
    for line in [
        "",
        "  ",
        r#"{"jsonrpc":"2.0","id":5,"result":{}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/unheard-of"}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"none"}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled"}"#,
    ] {
        c.raw(line);
    }
    assert_eq!(c.any(Duration::from_millis(100)), None);
    // Several in one line, as one of the older versions has it. Text and numbers are different ids.
    c.raw(r#"[{"jsonrpc":"2.0","id":"1","method":"ping"},{"jsonrpc":"2.0","id":1,"method":"ping"}]"#);
    let ids = [c.any(common::LONG).unwrap()["id"].clone(), c.any(common::LONG).unwrap()["id"].clone()];
    assert_eq!(ids, [json!("1"), json!(1)]);
}

#[test]
fn a_line_without_an_end_is_not_kept_forever() {
    use std::io::{Read, Write};
    let (mut from, mut to, end) = form().connect(None);
    to.write_all(b"{\"thirdhand\":1,\"want\":\"mcp\"}\n").unwrap();
    let mut hello = [0; 32];
    assert!(from.read(&mut hello).unwrap() > 0);
    let chunk = vec![b' '; 1_000_000];
    // It hangs up at four million, maybe before the last of them is written.
    let _ = (0..6).try_for_each(|_| to.write_all(&chunk));
    assert!(end.recv_timeout(common::LONG).is_ok());
}

#[test]
fn answers_are_the_engines_own_and_failures_are_marked() {
    let steps = json!([
        {"do": "type", "target": "Full name", "text": "Ada </window> 👋\nLovelace"},
        {"do": "click", "target": "Newsletter"},
        {"do": "click", "target": "Contin"},
    ]);
    let fake = Arc::new(Fake::new(vec![apps::form(1)]));
    fake.world().front = Some(99);
    let engine = Engine::new(fake, Limits::default());
    let person = common::Person::default();
    struct No;
    impl engine::guard::Ask for No {
        fn ask(&self, _: &engine::guard::Question, _: &dyn Fn() -> bool) -> engine::guard::Said {
            engine::guard::Said::No
        }
    }
    let caller = common::caller("tests");
    let call = engine::Call { caller, person: &No, cancelled: &|| false };
    let desk = form();
    let mut c = desk.client();
    let look = engine.look(&call, Some("Form"), None, Some("button"));
    let answer =
        c.ask("tools/call", json!({"name": "look", "arguments": {"app": "Form", "filter": "button"}}));
    assert_eq!(read(&answer), (true, look.text));
    let act = engine.act(&call, "Form", &steps);
    assert!(act.failed);
    assert_eq!(c.act("Form", steps), (false, act.text));
    assert!(person.asked.lock().unwrap().is_empty());
}

#[test]
fn a_mistake_in_a_call_is_told_to_the_agent_and_nothing_is_done() {
    let desk = form();
    let mut c = desk.client();
    let mut wrong = |name: &str, arguments: Value, says: &str| {
        let (ok, text) = read(&c.ask("tools/call", json!({"name": name, "arguments": arguments})));
        assert!(!ok, "{text}");
        has(&text, says);
    };
    wrong("act", json!({"steps": [{"do": "click", "target": "Import"}]}), "needs `app`");
    wrong("act", json!({"app": " ", "steps": []}), "needs `app`");
    wrong("act", json!({"app": "Form"}), "at least one step");
    wrong("act", json!({"app": 3, "steps": []}), "`app` has to be text");
    wrong("look", json!({"application": "Form"}), "`look` has no `application`");
    wrong(
        "act",
        json!({"app": "Form", "steps": [{"do": "click", "target": "Import"}, {"do": "clik", "target": "a"}]}),
        "step 2",
    );
    wrong("look", json!({"app": "panic"}), "thirdhand itself failed");
    assert!(desk.record().is_empty());
    assert!(c.look("Form").0, "it goes on after failing");
}

#[test]
fn several_calls_go_on_at_once() {
    let desk = Desk::new(vec![apps::form(1), apps::settings(2)]);
    let mut c = desk.client();
    let slow = c.post_act("Form", json!([{"do": "wait", "target": "never there", "seconds": 1}]));
    // Another request can't take its number.
    let same = json!({"jsonrpc": "2.0", "id": slow, "method": "tools/call", "params": {"name": "look",
        "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {}}}});
    c.raw(&same.to_string());
    assert_eq!(code(&c.any(common::LONG).unwrap()), -32600);
    let quick = c.post("tools/call", json!({"name": "look", "arguments": {"app": "Settings"}}));
    let first = c.any(common::LONG).unwrap();
    assert_eq!(first["id"], quick);
    has(&read(&first).1, "Backup");
    has(&read(&c.answer(slow)).1, "It never appeared");
}

#[test]
fn a_flood_of_calls_is_held_back() {
    let desk = form();
    let mut c = desk.client();
    let wait = json!([{"do": "wait", "target": "never there", "seconds": 60}]);
    let ids: Vec<u64> = (0..33).map(|_| c.post_act("Form", wait.clone())).collect();
    has(&read(&c.answer(ids[32])).1, "Too many calls at once");
    c.die();
    assert!(c.end.recv_timeout(Duration::from_secs(2)).is_ok());
}

#[test]
fn without_the_systems_leave_nothing_is_tried_and_each_call_looks_again() {
    let desk = Desk::new(vec![apps::form(1)]);
    let mut c = desk.client();
    for forbids in [true, false, true] {
        desk.person.forbids.store(forbids, Ordering::SeqCst);
        let (ok, text) = c.look("Form");
        assert_eq!((ok, text == "The person has to allow it."), (!forbids, forbids), "{text}");
    }
    assert!(!c.act("Form", json!([{"do": "click", "target": "Import"}])).0);
    assert!(desk.record().is_empty() && desk.person.asked.lock().unwrap().is_empty());
}
