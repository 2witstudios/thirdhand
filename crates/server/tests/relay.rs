//! The short-lived process an agent starts: it passes lines on, and ends with the agent.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write, pipe};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use common::{Desk, LONG, has};
use hands::fake::apps;
use serde_json::{Value, json};

/// An agent's process, joined to whatever `join` finds.
struct Joined {
    says: Option<PipeWriter>,
    hears: Receiver<Value>,
    done: Receiver<Result<(), String>>,
}

type Ends = (PipeReader, PipeWriter);

fn joined(join: impl FnMut() -> Result<Ends, String> + Send + 'static) -> Joined {
    let ((stdin, says), (hears, stdout)) = (pipe().unwrap(), pipe().unwrap());
    let ((tell, heard), (end, done)) = (channel(), channel());
    std::thread::spawn(move || end.send(server::relay((stdin, stdout), join)));
    std::thread::spawn(move || {
        for line in BufReader::new(hears).lines().map_while(Result::ok) {
            let _ = tell.send(serde_json::from_str(&line).unwrap());
        }
    });
    Joined { says: Some(says), hears: heard, done }
}

impl Joined {
    fn say(&mut self, message: &Value) {
        writeln!(self.says.as_mut().unwrap(), "{message}").unwrap();
    }

    fn hear(&self) -> Value {
        self.hears.recv_timeout(LONG).unwrap()
    }
}

fn request(id: impl Into<Value>, method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id.into(), "method": method, "params": params})
}

/// A process that stays, played by the test: what it hears, and where it answers.
struct Played(BufReader<PipeReader>, PipeWriter);

impl Played {
    /// Both sides of the link, with the first line answered already.
    fn new() -> (Played, Ends) {
        let ((from_host, mut to_agent), (from_agent, to_host)) = (pipe().unwrap(), pipe().unwrap());
        writeln!(to_agent, "{}", json!({"ok": true, "text": ""})).unwrap();
        (Played(BufReader::new(from_agent), to_agent), (from_host, to_host))
    }

    fn hear(&mut self) -> Value {
        let mut line = String::new();
        self.0.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn answer(&mut self, id: impl Into<Value>, result: &str) {
        writeln!(self.1, "{}", json!({"jsonrpc": "2.0", "id": id.into(), "result": result})).unwrap();
    }
}

#[test]
fn an_agent_is_joined_to_the_host_and_its_end_ends_both() {
    let desk = Desk::new(vec![apps::form(1)]);
    let (from, to, end) = desk.connect(None);
    let mut ends = Some((from, to));
    let mut agent = joined(move || ends.take().ok_or("only once".to_owned()));
    // A long line, larger than any buffer on the way.
    let name = "x".repeat(200_000);
    agent.say(&request(name.as_str(), "ping", &json!({})));
    let answer = agent.hear();
    let expected = (&json!(name), &json!({}));
    assert_eq!((&answer["id"], &answer["result"]), expected, "nothing of the link's own is passed on");
    agent.says = None;
    assert_eq!(agent.done.recv_timeout(LONG), Ok(Ok(())));
    assert_eq!(end.recv_timeout(LONG), Ok(server::Served::Done));
}

#[test]
fn an_agent_goes_on_with_the_next_host_and_hears_what_got_lost() {
    let ((mut one, first), (mut two, second)) = (Played::new(), Played::new());
    let (tried, tries) = channel();
    // The next one takes a while to come: the first time there is none.
    let mut all = vec![Ok(second), Err("it didn't start".to_owned()), Ok(first)];
    let mut agent = joined(move || {
        tried.send(()).unwrap();
        all.pop().unwrap()
    });
    let hello = request("hello", "initialize", &json!({"protocolVersion": "2025-06-18"}));
    agent.say(&hello);
    assert_eq!((one.hear()["want"].clone(), one.hear()), (json!("mcp"), hello.clone()));
    one.answer("hello", "first");
    assert_eq!(agent.hear()["result"], "first");
    for (id, cancelled) in [(1, false), (2, false), (3, true)] {
        agent.say(&request(id, "tools/call", &json!({})));
        assert_eq!(one.hear()["id"], id);
        if cancelled {
            let which =
                json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}});
            agent.say(&which);
            one.hear();
        }
    }
    one.answer(1, "done");
    assert_eq!(agent.hear()["result"], "done");
    drop(one);
    let lost = agent.hear();
    assert_eq!(lost["id"], 2, "the one without an answer, and only that");
    has(lost["error"]["message"].as_str().unwrap(), "it isn't known whether this was done");
    tries.recv_timeout(LONG).unwrap();
    assert!(tries.recv_timeout(Duration::from_millis(100)).is_err(), "nobody asked for the next one yet");
    agent.say(&request("alive", "ping", &json!({})));
    assert_eq!(
        agent.hear(),
        json!({"jsonrpc": "2.0", "id": "alive", "result": {}}),
        "nobody is started for that"
    );
    agent.say(&request(4, "tools/list", &json!({})));
    let refused = agent.hear();
    assert_eq!((&refused["id"], &refused["error"]["message"]), (&json!(4), &json!("it didn't start")));
    agent.say(&request(5, "tools/list", &json!({})));
    // It is told who is calling, as the one before was. Nothing is asked for a second time.
    assert_eq!((two.hear()["want"].clone(), two.hear()), (json!("mcp"), hello));
    two.answer("hello", "second");
    assert_eq!(two.hear()["id"], 5);
    two.answer(5, "here");
    let answer = agent.hear();
    assert_eq!((&answer["id"], &answer["result"]), (&json!(5), &json!("here")), "one hello is enough");
    assert!(agent.done.try_recv().is_err());
}

#[test]
fn another_version_or_a_stranger_gets_a_clear_answer() {
    let desk = Desk::new(vec![apps::form(1)]);
    for (first, says) in [
        (r#"{"thirdhand":2,"want":"mcp"}"#, "another version"),
        (r#"{"thirdhand":1,"want":"dance"}"#, "doesn't know that command"),
        ("GET / HTTP/1.1", "another version"),
    ] {
        let (from, mut to, end) = desk.connect(None);
        writeln!(to, "{first}").unwrap();
        let mut line = String::new();
        BufReader::new(from).read_line(&mut line).unwrap();
        has(&line, says);
        assert!(end.recv_timeout(LONG).is_ok());
    }
    // And an agent's process says so to whoever reads its errors.
    let ((from_host, mut to_agent), (_from_agent, to_host)) = (pipe().unwrap(), pipe().unwrap());
    writeln!(to_agent, "{}", json!({"ok": false, "text": "another version"})).unwrap();
    let mut ends = Some((from_host, to_host));
    let agent = joined(move || Ok(ends.take().unwrap()));
    assert_eq!(agent.done.recv_timeout(LONG), Ok(Err("another version".into())));
}
