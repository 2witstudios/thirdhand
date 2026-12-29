//! A client that has the question put in its own chat and reads nothing holds nothing up: neither the person's stop, nor
//! the app for others.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::io::{BufRead, BufReader};
use std::sync::mpsc::channel;
use std::time::Duration;

use common::asking::{arguments, form};
use common::mute::{Mute, full, look, over, pause, stop};
use common::{Client, Desk, LONG, read};
use hands::Role;
use hands::fake::w;
use serde_json::{Value, json};

/// An app with so much in it that few looks at it fill the pipe.
fn wordy() -> Desk {
    let desk = form();
    let long = |i: usize| w(Role::Text, &format!("{i} {}", "long ".repeat(50))).on(0);
    desk.fake.world().apps[0].widgets.extend((0..50).map(long));
    desk
}

fn a_look(client: &mut Client) -> (u64, String) {
    client.message("tools/call", json!({"name": "look", "arguments": {"app": "Form"}}))
}

fn an_act(client: &mut Client) -> (u64, String) {
    client.message("tools/call", json!({"name": "act", "arguments": arguments()}))
}

#[test]
fn the_persons_stop_ends_it() {
    let desk = form();
    let mute = full(&desk, Mute::new(&desk));
    stop(&desk);
    look(&desk);
    // Whenever it reads again, nobody is asked about what is over. The answer comes in place of the question.
    let (said, mute) = mute.answer();
    assert!(said.contains("Stopped by the person"), "{said}");
    assert!(!mute.rest().0.contains("input_required"));
    assert!(desk.person.asked.lock().unwrap().is_empty() && desk.record().is_empty());
}

#[test]
fn so_does_the_end_of_the_client() {
    let desk = form();
    let Mute { from, to, end, .. } = full(&desk, Mute::new(&desk));
    drop((from, to));
    over(&end);
    look(&desk);
}

/// It is asked as soon as it reads, if the call still waits.
#[test]
fn a_client_that_reads_late_is_asked() {
    let desk = form();
    let Mute { from, to, end, .. } = full(&desk, Mute::new(&desk));
    let (tell, asked) = channel();
    std::thread::spawn(move || {
        let mut lines = BufReader::new(from).lines().map_while(Result::ok);
        lines.by_ref().filter(|l| l.contains("input_required")).for_each(|l| drop(tell.send(l)));
    });
    assert!(asked.recv_timeout(LONG).is_ok(), "it was never asked");
    drop(to);
    over(&end);
}

/// Each question that couldn't be told keeps the place of its call, or there could be any number of them.
#[test]
fn a_client_that_asks_on_and_reads_nothing_comes_to_an_end() {
    let desk = wordy();
    let (mute, mut client) = (Mute::new(&desk), desk.friend());
    let looks = mute.fill(40, || a_look(&mut client));
    for _ in 0..40 {
        mute.send(an_act(&mut client));
        pause(60);
        stop(&desk);
    }
    let Mute { from, to, end, .. } = mute;
    let (tell, heard) = channel();
    std::thread::spawn(move || BufReader::new(from).lines().all(|line| tell.send(line.unwrap()).is_ok()));
    let hears = || std::iter::from_fn(|| heard.recv_timeout(Duration::from_secs(1)).ok());
    let mut all: Vec<String> = hears().collect();
    // One that came after them is asked now that somebody reads, and has the app until this.
    stop(&desk);
    all.extend(hears());
    // Now that it reads, each has its one answer, and there is room again.
    let count = |text: &str| all.iter().filter(|l| l.contains(text)).count();
    assert!(count("Too many calls at once") > 0 && count("input_required") <= 1, "{all:?}");
    assert_eq!(count(r#""id":"#), looks + 40, "{all:?}");
    for _ in 0..10 {
        to.send(an_act(&mut client).1).unwrap();
    }
    pause(300);
    stop(&desk);
    all = hears().collect();
    assert!(all.len() == 10 && !all.iter().any(|l| l.contains("Too many calls at once")), "{all:?}");
    drop(to);
    over(&end);
}

/// Stopped, and then cancelled before its question went out: nobody can come back for it, so it keeps no place.
#[test]
fn calls_that_are_stopped_and_then_cancelled_leave_room() {
    let desk = wordy();
    let (mute, mut client) = (Mute::new(&desk), desk.friend());
    mute.fill(40, || a_look(&mut client));
    for _ in 0..32 {
        let (id, line) = an_act(&mut client);
        mute.send((id, line));
        pause(60);
        stop(&desk);
        pause(60);
        let gone =
            json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}});
        mute.send((id, gone.to_string()));
    }
    let (last, line) = a_look(&mut client);
    mute.send((last, line));
    pause(300);
    let all: Vec<Value> = mute.rest().0.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let asked = |m: &&Value| m["result"]["resultType"] == "input_required";
    assert!(!all.iter().any(|m| m.to_string().contains("Too many calls at once")), "{all:?}");
    assert!(read(all.iter().find(|m| m["id"] == last).unwrap()).0);
    assert_eq!(all.iter().filter(asked).count(), 0, "{all:?}");
}
