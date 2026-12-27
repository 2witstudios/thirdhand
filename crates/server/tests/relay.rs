//! The short-lived process an agent starts: it passes lines on, and ends with either side.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::{BufRead, BufReader, Write, pipe};
use std::sync::mpsc::channel;
use std::time::Duration;

use common::{Desk, LONG};
use hands::fake::apps;
use serde_json::{Value, json};

#[test]
fn an_agent_is_joined_to_the_host_and_its_end_ends_both() {
    let desk = Desk::new(vec![apps::form(1)]);
    let (from_host, to_host, _end) = desk.connect(None);
    let ((stdin, mut agent), (hears, stdout)) = (pipe().unwrap(), pipe().unwrap());
    let (done, is_done) = channel();
    std::thread::spawn(move || done.send(server::link::relay((stdin, stdout), (from_host, to_host))));
    let mut hears = BufReader::new(hears);
    let mut line = String::new();
    // A long line, larger than any buffer on the way.
    let name = "x".repeat(200_000);
    writeln!(agent, "{}", json!({"jsonrpc": "2.0", "id": name, "method": "ping"})).unwrap();
    hears.read_line(&mut line).unwrap();
    let answer: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(
        (&answer["id"], &answer["result"]),
        (&json!(name), &json!({})),
        "nothing of the link's own is passed on"
    );
    drop(agent);
    assert_eq!(is_done.recv_timeout(LONG), Ok(Ok(())));
}

#[test]
fn the_agents_process_ends_when_the_host_does() {
    let ((from_host, mut to_agent), (mut from_agent, to_host)) = (pipe().unwrap(), pipe().unwrap());
    let ((stdin, agent), (_hears, stdout)) = (pipe().unwrap(), pipe().unwrap());
    let (done, is_done) = channel();
    std::thread::spawn(move || done.send(server::link::relay((stdin, stdout), (from_host, to_host))));
    let mut first = String::new();
    BufReader::new(&mut from_agent).read_line(&mut first).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&first).unwrap(), json!({"thirdhand": 1, "want": "mcp"}));
    writeln!(to_agent, "{}", json!({"ok": true, "text": ""})).unwrap();
    assert!(is_done.recv_timeout(Duration::from_millis(100)).is_err());
    drop(to_agent);
    assert_eq!(is_done.recv_timeout(LONG), Ok(Ok(())));
    drop(agent);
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
        common::has(&line, says);
        assert!(end.recv_timeout(LONG).is_ok());
    }
    // And an agent's process says so to whoever reads its errors.
    let ((from_host, mut to_agent), (_from_agent, to_host)) = (pipe().unwrap(), pipe().unwrap());
    writeln!(to_agent, "{}", json!({"ok": false, "text": "another version"})).unwrap();
    let ((stdin, _agent), (_hears, stdout)) = (pipe().unwrap(), pipe().unwrap());
    assert_eq!(server::link::relay((stdin, stdout), (from_host, to_host)), Err("another version".into()));
}
