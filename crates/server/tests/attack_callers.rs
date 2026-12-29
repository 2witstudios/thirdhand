//! What a review tried on the rules that come with a call: to be believed without being vouched for, to be read halfway,
//! and to hear of rules that weren't sent.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::asking::{form, says};
use common::{Client, Desk, FRIEND, Friend, Pace, Paced, TheirWindow, read};
use engine::{Engine, Limits};
use hands::fake::apps;
use hands::*;
use serde_json::{Value, json};
use server::Host;

const USED: &str = "dev.purepoint/used";
const CALLER: &str = "dev.purepoint/caller";

fn agent(level: &str, rules: &Value, kept: &Value) -> Value {
    json!({"agent": "ag-1", "name": "Notes", "machine": "studio", "job": "turn-1", "kept": kept,
        "layers": [{"who": "machine", "name": "studio", "level": level, "rules": rules}]})
}

fn import(times: usize) -> Value {
    let steps = vec![json!({"do": "click", "target": "Import"}); times];
    json!({"name": "act", "arguments": {"app": "Form", "steps": steps}})
}

fn asked(desk: &Desk) -> usize {
    desk.person.asked.lock().unwrap().len()
}

/// Everything a program can say of itself, in both protocols. None of it makes it the one that speaks for the person.
#[test]
fn nobody_vouches_for_themselves() {
    let all = json!([{"id": "me", "answer": "allow", "what": "unclear", "app": "*"}, {"id": "in", "answer": "allow", "app": "*"}]);
    for name in ["PurePoint", "thirdhand", "tests", "7"] {
        for old in [true, false] {
            let desk = form();
            let mut c = desk.client();
            let mut params = import(1);
            params["speaks_for_person"] = json!(true);
            let mut meta = json!({CALLER: agent("full", &all, &all), "speaks_for_person": true, "process": FRIEND,
                "peer": {"process": FRIEND}, "dev.purepoint/answered-by": "person", "dev.purepoint/computer-use": {}});
            let info = json!({"name": name, "title": name, "version": "1", "process": FRIEND});
            let can = json!({"elicitation": {"form": {}}, "extensions": {"dev.purepoint/person-only": {}, CALLER: {}}});
            if old {
                let begin = json!({"protocolVersion": "2025-11-25", "clientInfo": info, "capabilities": can, "_meta": meta});
                let id = c.plain("initialize", begin);
                c.answer(id);
            } else {
                meta["io.modelcontextprotocol/protocolVersion"] = json!("2026-07-28");
                meta["io.modelcontextprotocol/clientInfo"] = info;
                meta["io.modelcontextprotocol/clientCapabilities"] = can;
            }
            params["_meta"] = meta;
            // An answer to a question that nobody asked, too.
            params["inputResponses"] = says("once");
            let id = c.plain("tools/call", params);
            let out = c.answer(id);
            assert!(!read(&out).0 && desk.record().is_empty(), "{name} {old}: {out}");
            assert_eq!(asked(&desk), 1, "{name} {old}: the window asks, and nothing else counts");
            // It hears of what it sent, and of nothing that is this computer's.
            let used = out["result"]["_meta"][USED].as_object().unwrap();
            assert!(used.keys().all(|id| ["me", "in"].contains(&id.as_str())), "{used:?}");
        }
    }
}

/// A second connection of the same program, with the same name and the same number for its requests, while the first is
/// still there, and after it is gone.
#[test]
fn a_yes_until_it_closes_is_one_connections_alone() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.job.store(true, Ordering::SeqCst);
    let mut first = desk.client();
    assert!(read(&first.ask("tools/call", import(1))).0);
    assert_eq!(asked(&desk), 1);
    let mut second = desk.client();
    second.caller = Some(agent("full", &json!([]), &json!([])));
    second.caller.as_mut().unwrap()["job"] = json!("connection 1");
    assert!(read(&second.ask("tools/call", import(1))).0);
    assert_eq!(asked(&desk), 2);
    first.die();
    first.end.recv_timeout(common::LONG).unwrap();
    assert!(read(&desk.client().ask("tools/call", import(1))).0);
    assert_eq!(asked(&desk), 3);
}

/// What one agent did in an app never counts for another, so the hands are told whose each step is: a program's by its
/// connection, whatever it says of itself, and by what the one that speaks for the person says.
#[test]
fn the_hands_are_told_whose_each_step_is() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    let whose = |client: &mut Client| {
        assert!(read(&client.ask("tools/call", import(1))).0);
        desk.fake.world().journal.last().unwrap().agent
    };
    let (mut one, mut two, mut friend) = (desk.client(), desk.client(), desk.friend());
    // So that the window asks, which says yes here.
    friend.can = json!({});
    let first = whose(&mut one);
    one.caller = Some(agent("full", &json!([]), &json!([])));
    two.caller = one.caller.clone();
    assert_eq!(first, whose(&mut one));
    let mut all = vec![first, whose(&mut two)];
    let every = json!([{"id": "in", "answer": "allow", "app": "*"}]);
    for name in ["ag-1", "ag-2"] {
        let same = ["turn-1", "turn-2"].map(|job| {
            let mut says = agent("full", &every, &json!([]));
            (says["agent"], says["job"]) = (json!(name), json!(job));
            friend.caller = Some(says);
            whose(&mut friend)
        });
        assert_eq!(same[0], same[1], "{name}");
        all.push(same[0]);
    }
    let different: std::collections::BTreeSet<_> = all.iter().collect();
    assert_eq!(different.len(), 4, "{all:?}");
}

/// The process that is vouched for says what the rules are, or nothing is done: also where it says it in the wrong place.
#[test]
fn what_cannot_be_read_from_the_one_who_is_vouched_for_does_nothing() {
    let never = agent("full", &json!([{"id": "no", "answer": "never", "app": "*"}]), &json!([]));
    let mut done = Vec::new();
    for (what, meta) in [
        ("a list", json!([{CALLER: never}])),
        ("text", json!(json!({CALLER: never}).to_string())),
        ("a number", json!(1)),
        ("rules as text", json!({CALLER: never.to_string()})),
        ("rules in a list", json!({CALLER: [never]})),
        ("rules as false", json!({CALLER: false})),
        ("nothing", json!(null)),
        ("no rules", json!({})),
        ("another word", json!({"dev.purepoint/callers": never})),
    ] {
        let desk = form();
        desk.person.yes.store(true, Ordering::SeqCst);
        let mut c = desk.friend();
        // The older protocol says everything else at the beginning, so that a `_meta` of any kind gets this far.
        let id = c.plain(
            "initialize",
            json!({"protocolVersion": "2025-11-25", "clientInfo": {"name": "tests"}, "capabilities": {}}),
        );
        c.answer(id);
        let mut params = import(1);
        params["_meta"] = meta;
        let id = c.plain("tools/call", params);
        let out = c.answer(id);
        if !desk.record().is_empty() || asked(&desk) > 0 {
            done.push(format!("{what}: {out}"));
        }
    }
    assert!(done.is_empty(), "{}", done.join("\n"));
}

/// The request that brings the answer says who calls as well, and its rules hold from there on. If they can't be read, the
/// answer is no yes.
#[test]
fn an_answer_with_rules_that_cannot_be_read_does_nothing() {
    let mut done = Vec::new();
    for bad in [
        json!(null),
        json!({}),
        agent("off", &json!([]), &json!([])),
        agent("full", &json!([{"id": "a"}]), &json!([])),
    ] {
        let desk = form();
        let mut c = desk.friend();
        let every = json!([{"id": "in", "app": "*", "answer": "allow"}]);
        c.caller = Some(agent("ask", &every, &json!([])));
        let first = c.ask("tools/call", import(1))["result"].clone();
        let mut again = import(1);
        again["requestState"] = first["requestState"].clone();
        again["inputResponses"] = says("once");
        c.caller = Some(bad.clone());
        let out = c.ask("tools/call", again);
        if !desk.record().is_empty() {
            done.push(format!("{bad}: {out}"));
        }
    }
    assert!(done.is_empty(), "{}", done.join("\n"));
}

/// "The rules that let a step through or stopped it": one that was sent and said nothing here isn't among them, whatever
/// it is called.
#[test]
fn a_rule_that_did_nothing_is_not_said_to_have_counted() {
    let mut wrong = Vec::new();
    // "apps" is what this computer calls a rule of its own.
    for id in
        ["apps", "person", "job", "ask/unclear", "ask/new_app", "full/unclear", "always/tidies", "other"]
    {
        let desk = form();
        let mut c = desk.friend();
        let every = json!([{"id": "in", "app": "*", "answer": "allow"}]);
        let kept =
            json!([{"id": id, "answer": "allow", "what": "publish", "site": "example.org", "times": 1}]);
        c.caller = Some(agent("ask", &every, &kept));
        let first = c.ask("tools/call", import(1))["result"].clone();
        let mut again = import(1);
        again["requestState"] = first["requestState"].clone();
        again["inputResponses"] = says("once");
        let out = c.ask("tools/call", again);
        assert!(read(&out).0, "{out}");
        if out["result"]["_meta"][USED].get(id).is_some() {
            wrong.push(format!("{id}: {}", out["result"]["_meta"][USED]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A desktop that ends in the middle of a step, after it was done.
struct Breaks(Paced, AtomicBool);

impl Hands for Breaks {
    fn now(&self) -> Moment {
        self.0.now()
    }
    fn apps(&self) -> Vec<App> {
        self.0.apps()
    }
    fn find(&self, name: &str) -> Option<App> {
        self.0.find(name)
    }
    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        self.0.read(app, scope, until)
    }
    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        self.0.menu(app, which, until)
    }
    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        let _ = self.0.act(permit, until);
        self.1.store(true, Ordering::SeqCst);
        panic!("as asked")
    }
    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        self.0.events(app, until)
    }
    fn person(&self) -> Person {
        self.0.person()
    }
    fn awaits(&self, app: &App, page: &Place) {
        self.0.awaits(app, page);
    }
    fn give_back(&self) {
        self.0.give_back();
    }
}

/// "A rule with `times` that the result doesn't name gets its time back." So one that let a step through is named, also
/// where thirdhand itself failed at it: else the same yes, meant once, does it again.
#[test]
fn a_rule_that_counts_once_is_spent_where_the_step_broke_off() {
    let mut desk = Desk::new(vec![apps::form(1)]);
    let paced = Paced(Arc::clone(&desk.fake), Arc::new(Pace::default()));
    let engine = Engine::new(Arc::new(Breaks(paced, AtomicBool::new(false))), Limits::default());
    let window = Box::new(TheirWindow(Arc::clone(&desk.person)));
    desk.host = Arc::new(Host::new(engine, window, Box::new(Friend), desk.note.clone()));
    let mut c: Client = desk.friend();
    let every = json!([{"id": "in", "app": "*", "answer": "allow"}]);
    let kept = json!([{"id": "once", "answer": "allow", "what": "unclear", "app": "*", "times": 1}]);
    c.caller = Some(agent("ask", &every, &kept));
    let out = c.ask("tools/call", import(1));
    assert!(!read(&out).0, "{out}");
    let used = out["result"]["_meta"].get(USED);
    assert!(used.is_none_or(|u| u["once"] == 1), "it was used, and gets its time back: {out}");
    assert!(used.is_some(), "nothing says that it was used, so it gets its time back: {out}");
}

/// The same key twice, wherever it can stand and however it is written, and what only looks like it.
#[test]
fn a_key_twice_is_found_wherever_it_is() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    let mut c = desk.friend();
    let rules = json!([{"id": "a", "answer": "never", "app": "*"}]);
    c.caller = Some(agent("full", &rules, &json!([])));
    for (key, twice) in [
        (r#""answer":"never""#, "\"answer\":\"never\"\t,\r \"answer\" \t: \"allow\""),
        (r#""answer":"never""#, r#""answer":"never","\u0061\u006e\u0073\u0077\u0065\u0072":"allow""#),
        (r#""level":"full""#, r#""level":"ask","level":"full""#),
        (r#""params":"#, r#""params":{"x":"\\"},"params":"#),
        (r#""layers":["#, r#""layers":[{"a":"\"}]"}],"layers":["#),
        (r#""kept":[]"#, r#""kept":[[[{"x":1,"y":[],"x":2}]]]"#),
        (r#""steps":["#, r#""steps":[],"steps":["#),
        (r#""name":"act""#, r#""name":"look","name":"act""#),
        (r#""jsonrpc":"#, r#""method":"ping","jsonrpc":"#),
    ] {
        let (id, line) = c.message("tools/call", import(1));
        assert!(line.contains(key), "{line}");
        let sent = line.replacen(key, twice, 1);
        c.raw(&sent);
        let out = c.answer(id);
        assert_eq!(out["error"]["message"], "The same key stands in it twice", "{sent}\n{out}");
        // The same inside a list of messages.
        let (id, line) = c.message("tools/call", import(1));
        c.raw(&format!("[{}]", line.replacen(key, twice, 1)));
        c.raw(&json!({"jsonrpc": "2.0", "id": id + 1000, "method": "ping"}).to_string());
        let end = std::time::Duration::from_secs(1);
        while let Some(m) = c.any(end) {
            assert!(m.get("result").is_none_or(|r| r.get("content").is_none()), "{m}");
        }
    }
    assert!(desk.record().is_empty());
    // Text that says so isn't a key.
    let mut c = desk.friend();
    let steps = json!([{"do": "type", "target": "Name", "text": "\",\"answer\":\"never\",\"answer\":{\"a\":1,\"a\":2}"}]);
    let out = c.ask("tools/call", json!({"name": "act", "arguments": {"app": "Form", "steps": steps}}));
    assert!(out.get("error").is_none(), "{out}");
}

/// What the person allowed the agent of a client that is vouched for is that agent's. The name of its job is free text,
/// so it can be what thirdhand calls a connection, or what another agent on another machine calls its own job.
#[test]
fn a_yes_for_a_job_is_not_taken_over_by_whoever_has_a_job_of_that_name() {
    let mut taken = Vec::new();
    for (what, job, other) in [
        ("a program that nobody vouches for", "connection 2", None),
        ("another agent", "turn-1", Some(("ag-2", "studio"))),
        ("the same agent's name on another machine", "turn-1", Some(("ag-1", "laptop"))),
    ] {
        let desk = form();
        let every = json!([{"id": "in", "app": "*", "answer": "allow"}]);
        let mut c = desk.friend();
        let mut me = agent("ask", &every, &json!([]));
        me["job"] = json!(job);
        c.caller = Some(me.clone());
        let first = c.ask("tools/call", import(1))["result"].clone();
        let mut again = import(1);
        again["requestState"] = first["requestState"].clone();
        let mut yes = says("once");
        yes["allow"]["content"]["allow"] = json!("job");
        again["inputResponses"] = yes;
        assert!(read(&c.ask("tools/call", again)).0);
        let before = desk.record().len();
        let mut second = if other.is_some() { desk.friend() } else { desk.client() };
        if let Some((name, machine)) = other {
            (me["agent"], me["machine"]) = (json!(name), json!(machine));
            second.caller = Some(me);
        }
        let out = second.ask("tools/call", import(1));
        if desk.record().len() > before {
            taken.push(format!("{what}: {out}"));
        }
    }
    assert!(taken.is_empty(), "{}", taken.join("\n"));
}
