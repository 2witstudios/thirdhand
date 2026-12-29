//! A question that comes up in thirdhand's own window is told to the client at once, and why it isn't in its chat; and
//! what the rules count for of a client that isn't trusted.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::asking::{form, says};
use common::{Client, Desk, LONG, caller, has, read};
use engine::guard::FOR_FILES;
use hands::Role;
use hands::fake::w;
use serde_json::{Value, json};
use server::{Known, Peer, Strangers, Who};

const STRANGER: &str = "thirdhand can't tell that this program speaks for you";
const USED: &str = "dev.purepoint/used";

fn risky(targets: &[&str]) -> Value {
    let steps: Vec<Value> =
        targets.iter().map(|t| json!({"do": "click", "target": t, "risky": true})).collect();
    json!({"name": "act", "arguments": {"app": "Form", "steps": steps}})
}

/// Asks for this and wants news of it by this token.
fn post(c: &mut Client, params: Value, token: &Value) -> u64 {
    let (id, line) = c.message("tools/call", params);
    let mut whole: Value = serde_json::from_str(&line).unwrap();
    whole["params"]["_meta"]["progressToken"] = token.clone();
    c.raw(&whole.to_string());
    id
}

fn note(token: &Value, count: u64, why: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {
        "progressToken": token, "progress": count,
        "message": format!("thirdhand asks in its own window on this computer, for 60 seconds: {why}"),
        "_meta": {"dev.purepoint/asked-in-window": {"why": why, "seconds": 60}}}})
}

/// A client that says it can ask the person, which nobody vouches for.
fn stranger(desk: &Desk) -> Client {
    let mut c = desk.client();
    c.can = desk.friend().can;
    c
}

/// The person may be far from the window, so that it is there can't wait until it is over.
#[test]
fn a_client_hears_of_the_window_while_it_is_open() {
    let desk = form();
    desk.person.away.store(true, Ordering::SeqCst);
    let mut c = stranger(&desk);
    let token = json!("turn-1/3");
    let id = post(&mut c, risky(&["Import"]), &token);
    assert_eq!(c.any(LONG).unwrap(), note(&token, 1, STRANGER));
    // Nothing more until the person has answered.
    assert_eq!(c.any(Duration::from_millis(200)), None);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.person.away.store(false, Ordering::SeqCst);
    let out = c.any(LONG).unwrap();
    assert!(out["id"] == id && read(&out).0, "{out}");
}

#[test]
fn each_window_of_a_call_is_told_and_counted() {
    let desk = form();
    desk.person.yes.store(true, Ordering::SeqCst);
    let mut c = stranger(&desk);
    post(&mut c, risky(&["Import", "Import"]), &json!(7));
    let asked = || desk.person.asked.lock().unwrap().len();
    for count in [1, 2] {
        assert_eq!(c.any(LONG).unwrap(), note(&json!(7), count, STRANGER));
    }
    assert!(read(&c.any(LONG).unwrap()).0);
    assert_eq!(asked(), 2);
    // A call that asks nothing has no news.
    let id = post(&mut c, json!({"name": "look", "arguments": {"app": "Form"}}), &json!(8));
    assert_eq!((c.any(LONG).unwrap()["id"].clone(), asked()), (json!(id), 2));
}

#[test]
fn only_a_client_that_wants_it_is_told() {
    let desk = form();
    let can = desk.friend().can;
    let odd = [json!(null), json!(true), json!({"a": 1}), json!([1])];
    for (can, token) in odd.into_iter().map(|t| (can.clone(), t)).chain([(json!({}), json!("t"))]) {
        let mut c = desk.client();
        c.can = can;
        let id = post(&mut c, risky(&["Import"]), &token);
        assert_eq!(c.any(LONG).unwrap()["id"], id, "{token}");
    }
    assert_eq!(desk.person.asked.lock().unwrap().len(), 5);
}

#[test]
fn a_client_that_is_trusted_hears_only_of_what_its_chat_cannot_show() {
    let desk = form();
    let long = "Continue ".repeat(40).trim_end().to_owned();
    let at = desk.fake.world().apps[0].widgets.iter().position(|w| w.control.label == "Continue").unwrap();
    desk.fake.world().apps[0].widgets[at].control.label.clone_from(&long);
    let steps = risky(&["Import", &long]);
    let mut c = desk.friend();
    post(&mut c, steps.clone(), &json!("first"));
    let asked = c.any(LONG).unwrap()["result"].clone();
    assert_eq!(asked["resultType"], "input_required", "{asked}");
    // The call goes on under a new request, and that is the one that waits.
    let mut again = steps;
    again["requestState"] = asked["requestState"].clone();
    again["inputResponses"] = says("once");
    let id = post(&mut c, again, &json!("second"));
    assert_eq!(c.any(LONG).unwrap(), note(&json!("second"), 1, "the question is too long for a chat"));
    assert_eq!(c.any(LONG).unwrap()["id"], id);
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
}

/// Knows why nobody is trusted yet, and notes whom it was asked about.
struct Waits(Arc<Mutex<Vec<Option<u32>>>>);

impl Who for Waits {
    fn is(&self, _: &Peer, says: &str) -> Known {
        Known { caller: caller(says), speaks_for_person: false }
    }
    fn why(&self, peer: &Peer) -> String {
        self.0.lock().unwrap().push(peer.process);
        "it wasn't introduced yet".to_owned()
    }
}

#[test]
fn why_is_what_is_known_of_the_process_that_asks() {
    let (mut desk, about) = (form(), Arc::default());
    let who = Box::new(Waits(Arc::clone(&about)));
    desk.host = Arc::new(Desk::host_with(&desk.fake, &desk.person, &desk.note, who));
    let mut c = desk.friend();
    post(&mut c, risky(&["Import"]), &json!(1));
    assert_eq!(c.any(LONG).unwrap(), note(&json!(1), 1, "it wasn't introduced yet"));
    assert_eq!(*about.lock().unwrap(), [Some(common::FRIEND)]);
    assert_eq!(Strangers.why(&Peer { process: Some(common::FRIEND), token: None }), STRANGER);
}

fn rules(level: &str, rules: &Value, kept: &Value) -> Value {
    json!({"agent": "ag-1", "name": "Notes", "machine": "studio", "job": "turn-1", "kept": kept,
        "layers": [{"who": "machine", "name": "studio", "level": level, "rules": rules}]})
}

#[test]
fn a_stranger_can_only_make_the_rules_stricter() {
    let none = json!([]);
    let never = json!([{"id": "no", "app": "*", "answer": "never"}]);
    let all = json!([{"id": "in", "app": "*", "answer": "allow"}, {"id": "any", "what": "unclear", "app": "*", "answer": "allow"}]);
    let import = || json!({"name": "act", "arguments": {"app": "Form", "steps": [{"do": "click", "target": "Import"}]}});
    // How often the window asks, and whether their yes there gets it done.
    for (what, sent, asked, done) in [
        ("nothing", None, 1, true),
        ("their never", Some(rules("full", &never, &none)), 0, false),
        ("their allow", Some(rules("full", &all, &none)), 1, true),
        ("their always", Some(rules("full", &all, &all)), 1, true),
        ("half a rule", Some(rules("full", &json!([{"id": "a"}]), &none)), 0, false),
        ("no layers", Some(json!({"name": "Notes", "layers": []})), 0, false),
    ] {
        let desk = form();
        desk.person.yes.store(true, Ordering::SeqCst);
        let mut c = desk.client();
        c.caller = sent;
        let out = c.ask("tools/call", import());
        let count = desk.person.asked.lock().unwrap().len();
        assert_eq!((count, desk.record().len()), (asked, usize::from(done)), "{what}: {out}");
        assert_eq!(read(&out).0, done, "{what}: {out}");
        let used = &out["result"]["_meta"][USED];
        assert_eq!(used["no"] == 1, what == "their never", "{out}");
        assert_eq!(used.is_null(), !["their never", "their allow", "their always"].contains(&what), "{out}");
    }
}

/// Reading an app that this computer lets everyone read.
#[test]
fn what_a_stranger_asks_the_person_about_is_asked() {
    let desk = form();
    let mut c = desk.client();
    let look = || json!({"name": "look", "arguments": {"app": "Form"}});
    assert!(read(&c.ask("tools/call", look())).0 && desk.person.asked.lock().unwrap().is_empty());
    c.caller = Some(rules("ask", &json!([]), &json!([])));
    let (ok, text) = read(&c.ask("tools/call", look()));
    assert!(!ok, "{text}");
    has(&text, "didn't allow it");
    assert_eq!(desk.person.asked.lock().unwrap()[0].caller, "tests");
}

/// One that asks for much and reads nothing: then nothing more can be written to it.
#[test]
fn a_client_that_reads_nothing_keeps_neither_the_window_nor_the_app() {
    let desk = form();
    desk.person.away.store(true, Ordering::SeqCst);
    desk.person.pace.slow.store(500, Ordering::SeqCst);
    let (mut from, mut to, end) = desk.connect(None);
    to.write_all(b"{\"thirdhand\":1,\"want\":\"mcp\"}\n").unwrap();
    let mut client = desk.friend();
    client.caller = None;
    let mut steps = risky(&["Import"]);
    let slow = json!({"do": "click", "target": "Newsletter"});
    steps["arguments"]["steps"].as_array_mut().unwrap().insert(0, slow);
    let (_, line) = client.message("tools/call", steps);
    let mut call: Value = serde_json::from_str(&line).unwrap();
    call["params"]["_meta"]["progressToken"] = json!(1);
    to.write_all(format!("{call}\n").as_bytes()).unwrap();
    // While the first step is done. On a thread of its own: once nobody takes its answers thirdhand reads no further, and on
    // Windows a pipe holds only a few of these.
    let more: Vec<String> = (0..100).map(|_| client.message("tools/list", json!({})).1).collect();
    let writes = std::thread::spawn(move || more.iter().for_each(|m| writeln!(to, "{m}").unwrap()));
    let began = Instant::now();
    while desk.person.asked.lock().unwrap().is_empty() {
        assert!(began.elapsed() < LONG, "the window never came");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(desk.host.stop());
    desk.host.go_on().unwrap();
    let began = Instant::now();
    let look = desk.client().ask("tools/call", json!({"name": "look", "arguments": {"app": "Form"}}));
    assert!(read(&look).0 && began.elapsed() < Duration::from_secs(5), "{look}");
    // It was as full as it had to be.
    let mut all = String::new();
    from.read_to_string(&mut all).unwrap();
    writes.join().unwrap();
    assert!(all.len() > 2 * 65536, "{}", all.len());
    // Whenever it reads again, news of a window never comes after the answer.
    let news = all.lines().position(|l| l.contains("asked-in-window"));
    let answer = all.lines().position(|l| l.contains("Stopped by the person")).unwrap();
    assert!(news.is_none_or(|news| news < answer), "{news:?} {answer}");
    end.recv_timeout(LONG).unwrap();
}

/// Takes long to find out why.
struct Slow;

impl Who for Slow {
    fn is(&self, _: &Peer, says: &str) -> Known {
        Known { caller: caller(says), speaks_for_person: false }
    }
    fn why(&self, _: &Peer) -> String {
        std::thread::sleep(Duration::from_millis(400));
        "late".to_owned()
    }
}

#[test]
fn news_that_is_late_holds_nothing_up_and_isnt_told_any_more() {
    let mut desk = form();
    desk.host = Arc::new(Desk::host_with(&desk.fake, &desk.person, &desk.note, Box::new(Slow)));
    let mut c = stranger(&desk);
    let id = post(&mut c, risky(&["Import"]), &json!(1));
    assert_eq!(c.any(LONG).unwrap()["id"], id);
    assert_eq!(c.any(Duration::from_millis(600)), None);
}

/// Each rule may be looked at for each of the others, while the app is this agent's.
#[test]
fn a_stranger_has_no_rules_by_the_thousand() {
    let look = || json!({"name": "look", "arguments": {"app": "Form"}});
    let many = |n: usize| {
        let one = |i| json!({"id": format!("{i}"), "app": "com.example.other", "answer": "never"});
        rules("full", &(0..n).map(one).collect(), &json!([]))
    };
    let desk = form();
    for (mut c, n, fine) in
        [(desk.client(), 499, true), (desk.client(), 500, false), (desk.friend(), 2000, true)]
    {
        c.caller = Some(many(n));
        let (ok, text) = read(&c.ask("tools/call", look()));
        assert_eq!((ok, text.contains("too many")), (fine, !fine), "{n}: {text}");
    }
}

/// Our own names for rules say something to the person. Another's rule of that name doesn't.
#[test]
fn a_rule_that_is_called_like_one_of_ours_says_nothing_for_us() {
    let desk = form();
    let mut c = desk.client();
    let ours = json!([{"id": "in", "app": "*", "answer": "allow"},
        {"id": "always/files", "what": "unclear", "app": "*", "answer": "ask"}]);
    c.caller = Some(rules("full", &ours, &json!([])));
    c.ask(
        "tools/call",
        json!({"name": "act", "arguments": {"app": "Form", "steps": [{"do": "click", "target": "Import"}]}}),
    );
    let what = desk.person.asked.lock().unwrap()[0].what.clone();
    assert!(!what.contains(FOR_FILES), "{what}");
}

/// Counts how often it was asked who calls, and why nobody vouches for them.
struct Counts(Arc<[AtomicUsize; 2]>);

impl Who for Counts {
    fn is(&self, _: &Peer, says: &str) -> Known {
        self.0[0].fetch_add(1, Ordering::SeqCst);
        Known { caller: caller(says), speaks_for_person: false }
    }
    fn why(&self, _: &Peer) -> String {
        self.0[1].fetch_add(1, Ordering::SeqCst);
        STRANGER.to_owned()
    }
}

/// Each call and each piece of news has a thread, which hangs for as long as the client doesn't read.
#[test]
fn a_client_that_reads_nothing_and_asks_on_leaves_few_threads_behind() {
    let (mut desk, count) = (form(), Arc::<[AtomicUsize; 2]>::default());
    desk.host =
        Arc::new(Desk::host_with(&desk.fake, &desk.person, &desk.note, Box::new(Counts(Arc::clone(&count)))));
    // So that few answers fill the pipe.
    let long = |i: usize| w(Role::Text, &format!("{i} {}", "long ".repeat(50))).on(0);
    desk.fake.world().apps[0].widgets.extend((0..50).map(long));
    let mut client = stranger(&desk);
    let mut line = |params: Value| {
        let mut call: Value = serde_json::from_str(&client.message("tools/call", params).1).unwrap();
        call["params"]["_meta"]["progressToken"] = json!(1);
        format!("{call}\n")
    };
    let (from, mut to, end) = desk.connect(None);
    to.write_all(b"{\"thirdhand\":1,\"want\":\"mcp\"}\n").unwrap();
    // Until the count of calls stands still.
    let calls = || {
        let mut was = usize::MAX;
        while was != count[0].load(Ordering::SeqCst) {
            was = count[0].load(Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(700));
        }
        was
    };
    for _ in 0..20 {
        to.write_all(line(json!({"name": "look", "arguments": {"app": "Form"}})).as_bytes()).unwrap();
    }
    assert_eq!(calls(), 20);
    // Its answers are waiting by now, and so does everything after: 32 calls, one that is told they are too many, and
    // before them those of the 20 that were answered while there was room.
    let look = json!({"name": "look", "arguments": {"app": "Form"}});
    let more: Vec<String> =
        (0..105).map(|i| line(if i < 5 { risky(&["Import"]) } else { look.clone() })).collect();
    let writes = std::thread::spawn(move || {
        for call in more {
            // Each is done before the next comes, all but for its answer.
            std::thread::sleep(Duration::from_millis(15));
            let _ = to.write_all(call.as_bytes());
        }
    });
    assert!((33..=53).contains(&calls()), "{count:?}");
    assert_eq!((count[1].load(Ordering::SeqCst), desk.person.asked.lock().unwrap().len()), (1, 5));
    drop(from);
    writes.join().unwrap();
    end.recv_timeout(LONG).unwrap();
}
