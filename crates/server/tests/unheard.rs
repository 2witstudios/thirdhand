//! A client that has the question put in its own chat and reads nothing holds nothing up: neither the person's stop, nor
//! the app for others.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Read, Write};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use common::asking::{arguments, form};
use common::{Desk, FRIEND, LONG, read};
use hands::Role;
use hands::fake::w;
use serde_json::{Value, json};
use server::Served;

/// Its call has come to the question, and there is no room for that to be written.
fn full(desk: &Desk) -> (PipeReader, PipeWriter, Receiver<Served>) {
    desk.person.pace.slow.store(500, Ordering::SeqCst);
    let (from, mut to, end) = desk.connect(Some(FRIEND));
    to.write_all(b"{\"thirdhand\":1,\"want\":\"mcp\"}\n").unwrap();
    let mut client = desk.friend();
    let steps = json!([{"do": "type", "target": "Full name", "text": "Ana"}, {"do": "click", "target": "Import", "risky": true}]);
    let act = json!({"name": "act", "arguments": {"app": "Form", "steps": steps}});
    to.write_all(format!("{}\n", client.message("tools/call", act).1).as_bytes()).unwrap();
    // While the first step is done.
    for _ in 0..100 {
        to.write_all(format!("{}\n", client.message("tools/list", json!({})).1).as_bytes()).unwrap();
    }
    let began = Instant::now();
    while desk.person.pace.begun.load(Ordering::SeqCst) == 0 {
        assert!(began.elapsed() < LONG, "the first step never began");
        std::thread::sleep(Duration::from_millis(10));
    }
    // The first step, and the way to the question.
    std::thread::sleep(Duration::from_millis(1500));
    (from, to, end)
}

fn look(desk: &Desk) -> Value {
    let began = Instant::now();
    let look = desk.client().ask("tools/call", json!({"name": "look", "arguments": {"app": "Form"}}));
    assert!(read(&look).0 && began.elapsed() < Duration::from_secs(5), "{look}");
    look
}

#[test]
fn the_persons_stop_ends_it() {
    let desk = form();
    let (mut from, to, end) = full(&desk);
    assert!(desk.host.stop());
    desk.host.go_on().unwrap();
    look(&desk);
    // Whenever it reads again, nobody is asked about what is over. The answer comes in place of the question.
    drop(to);
    let mut all = String::new();
    from.read_to_string(&mut all).unwrap();
    assert!(all.len() > 2 * 65536, "{}", all.len());
    assert!(all.contains("Stopped by the person") && !all.contains("input_required"), "{all}");
    end.recv_timeout(LONG).unwrap();
    assert!(desk.person.asked.lock().unwrap().is_empty() && desk.record().is_empty());
}

#[test]
fn so_does_the_end_of_the_client() {
    let desk = form();
    let (from, to, end) = full(&desk);
    drop((from, to));
    end.recv_timeout(Duration::from_secs(5)).unwrap();
    look(&desk);
}

/// It is asked as soon as it reads, if the call still waits.
#[test]
fn a_client_that_reads_late_is_asked() {
    let desk = form();
    let (mut from, to, end) = full(&desk);
    let reads = std::thread::spawn(move || {
        let mut all = String::new();
        from.read_to_string(&mut all).unwrap();
        all
    });
    std::thread::sleep(Duration::from_millis(500));
    drop(to);
    end.recv_timeout(LONG).unwrap();
    assert!(reads.join().unwrap().contains("input_required"));
}

/// Each question that couldn't be told keeps the place of its call, or there could be any number of them.
#[test]
fn a_client_that_asks_on_and_reads_nothing_comes_to_an_end() {
    let desk = form();
    // So that few answers fill the pipe.
    let long = |i: usize| w(Role::Text, &format!("{i} {}", "long ".repeat(50))).on(0);
    desk.fake.world().apps[0].widgets.extend((0..50).map(long));
    let (from, mut to, end) = desk.connect(Some(FRIEND));
    to.write_all(b"{\"thirdhand\":1,\"want\":\"mcp\"}\n").unwrap();
    let mut client = desk.friend();
    let mut line = |params: Value| format!("{}\n", client.message("tools/call", params).1);
    for _ in 0..10 {
        to.write_all(line(json!({"name": "look", "arguments": {"app": "Form"}})).as_bytes()).unwrap();
    }
    std::thread::sleep(Duration::from_millis(1500));
    for _ in 0..40 {
        to.write_all(line(json!({"name": "act", "arguments": arguments()})).as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(60));
        assert!(desk.host.stop());
        desk.host.go_on().unwrap();
    }
    let (tell, heard) = channel();
    std::thread::spawn(move || BufReader::new(from).lines().all(|line| tell.send(line.unwrap()).is_ok()));
    let hears = || std::iter::from_fn(|| heard.recv_timeout(Duration::from_secs(1)).ok());
    let mut all: Vec<String> = hears().collect();
    // One that came after them is asked now that somebody reads, and has the app until this.
    assert!(desk.host.stop());
    desk.host.go_on().unwrap();
    all.extend(hears());
    // Now that it reads, each has its one answer, and there is room again.
    let count = |text: &str| all.iter().filter(|l| l.contains(text)).count();
    assert!(count("Too many calls at once") > 0 && count("input_required") <= 1, "{all:?}");
    assert_eq!(count(r#""id":"#), 50, "{all:?}");
    for _ in 0..10 {
        to.write_all(line(json!({"name": "act", "arguments": arguments()})).as_bytes()).unwrap();
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(desk.host.stop());
    all = hears().collect();
    assert!(all.len() == 10 && !all.iter().any(|l| l.contains("Too many calls at once")), "{all:?}");
    drop(to);
    end.recv_timeout(LONG).unwrap();
}

/// Stopped, and then cancelled before its question went out: nobody can come back for it, so it keeps no place.
#[test]
fn calls_that_are_stopped_and_then_cancelled_leave_room() {
    let desk = form();
    let long = |i: usize| w(Role::Text, &format!("{i} {}", "long ".repeat(50))).on(0);
    desk.fake.world().apps[0].widgets.extend((0..50).map(long));
    let (from, mut to, end) = desk.connect(Some(FRIEND));
    to.write_all(b"{\"thirdhand\":1,\"want\":\"mcp\"}\n").unwrap();
    let mut client = desk.friend();
    let look = json!({"name": "look", "arguments": {"app": "Form"}});
    for _ in 0..10 {
        let line = client.message("tools/call", look.clone()).1;
        to.write_all(format!("{line}\n").as_bytes()).unwrap();
    }
    std::thread::sleep(Duration::from_millis(1500));
    for _ in 0..32 {
        let (id, line) = client.message("tools/call", json!({"name": "act", "arguments": arguments()}));
        to.write_all(format!("{line}\n").as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(60));
        assert!(desk.host.stop());
        desk.host.go_on().unwrap();
        std::thread::sleep(Duration::from_millis(60));
        let gone =
            json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}});
        to.write_all(format!("{gone}\n").as_bytes()).unwrap();
    }
    let (last, line) = client.message("tools/call", look);
    to.write_all(format!("{line}\n").as_bytes()).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    drop(to);
    let all: Vec<Value> =
        BufReader::new(from).lines().map(|line| serde_json::from_str(&line.unwrap()).unwrap()).collect();
    end.recv_timeout(LONG).unwrap();
    let asked = |m: &&Value| m["result"]["resultType"] == "input_required";
    assert!(!all.iter().any(|m| m.to_string().contains("Too many calls at once")), "{all:?}");
    assert!(read(all.iter().find(|m| m["id"] == last).unwrap()).0);
    assert_eq!(all.iter().filter(asked).count(), 0, "{all:?}");
}
