//! The server over the pipe that clients really come by. Nothing here opens a window: the apps and the person are played.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "../../../crates/server/tests/common/mod.rs"]
mod common;

use std::io::{BufRead, BufReader, Write};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use common::{Desk, LONG, read};
use hands::fake::apps;
use serde_json::{Value, json};
use server::Peer;
use windows_hands::pipe::{self, Pipe};

/// The pipe's name goes by the program, so this one has its own.
fn join() -> Pipe {
    let end = Instant::now() + LONG;
    loop {
        if let Some(pipe) = pipe::connect() {
            return pipe;
        }
        assert!(Instant::now() < end, "nobody serves");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// It asks on and reads nothing, so both ways fill up. The question's window comes all the same, the person's stop holds, and
/// another client is served. Once it reads again it gets every answer.
#[test]
fn a_client_that_reads_nothing_holds_up_nobody() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.person.away.store(true, Ordering::SeqCst);
    desk.person.pace.slow.store(500, Ordering::SeqCst);
    let (host, (over, end)) = (Arc::clone(&desk.host), channel());
    std::thread::spawn(move || {
        pipe::listen(|pipe| {
            let (host, over) = (Arc::clone(&host), over.clone());
            std::thread::spawn(move || {
                let peer = Peer { process: pipe.client(), token: None };
                let _ = over.send(host.serve(pipe.clone(), pipe, peer));
            });
        })
    });
    let mut to = join();
    let from = to.clone();
    let mut client = desk.client();
    let steps =
        json!([{"do": "click", "target": "Newsletter"}, {"do": "click", "target": "Import", "risky": true}]);
    let act = json!({"name": "act", "arguments": {"app": "Form", "steps": steps}});
    let mut call: Value = serde_json::from_str(&client.message("tools/call", act).1).unwrap();
    call["params"]["_meta"]["progressToken"] = json!(1);
    let more: Vec<String> = (0..400).map(|_| client.message("tools/list", json!({})).1).collect();
    let writes = std::thread::spawn(move || {
        writeln!(to, "{}\n{call}", json!({"thirdhand": 1, "want": "mcp"})).unwrap();
        more.iter().for_each(|m| to.write_all(format!("{m}\n").as_bytes()).unwrap());
    });
    let began = Instant::now();
    while desk.person.asked.lock().unwrap().is_empty() {
        assert!(began.elapsed() < LONG, "the window never came");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(!writes.is_finished(), "it was never full, so this shows nothing");
    let began = Instant::now();
    assert!(desk.host.stop());
    desk.host.go_on().unwrap();
    let look = desk.client().ask("tools/call", json!({"name": "look", "arguments": {"app": "Form"}}));
    assert!(read(&look).0 && began.elapsed() < Duration::from_secs(5), "{look}");
    // The 400, and that of the call.
    let mut from = BufReader::new(from);
    let mut answers = 0;
    while answers < 401 {
        let mut line = String::new();
        assert!(from.read_line(&mut line).unwrap() > 0, "it ended after {answers} answers");
        answers += usize::from(line.contains("\"id\""));
    }
    writes.join().unwrap();
    drop(from);
    end.recv_timeout(LONG).unwrap();
}
