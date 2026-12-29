//! A client over the pipe that clients really come by: its question goes into its own chat, and it reads nothing. Nothing here
//! opens a window: the apps and the person are played.
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "../../../crates/server/tests/common/mod.rs"]
mod common;

use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use common::asking::form;
use common::mute::{
    Mute, Out, Waits, a_call, asks_with_no_room, full, look, over, pause, stands, stop, until,
};
use common::{Desk, FRIEND};
use serde_json::json;
use server::{Peer, Served};
use windows_hands::pipe::{self, Pipe};

/// The pipe's name goes by the program, so this one has its own.
fn join() -> Pipe {
    let mut joined = None;
    until("somebody serves", || {
        joined = pipe::connect();
        joined.is_some()
    });
    joined.unwrap()
}

fn listen(desk: &Desk) -> (Receiver<Served>, Waits) {
    let (host, waits, (ended, end)) = (Arc::clone(&desk.host), Waits::default(), channel());
    let out = Arc::clone(&waits);
    std::thread::spawn(move || {
        pipe::listen(|pipe| {
            let (host, ended, out) = (Arc::clone(&host), ended.clone(), Out(pipe.clone(), Arc::clone(&out)));
            let peer = Peer { process: Some(FRIEND), token: None };
            std::thread::spawn(move || ended.send(host.serve(pipe, out, peer)));
        })
    });
    (end, waits)
}

/// One test, as a program has one such pipe. The person's stop holds, the app is free for others, and the connection ends with
/// the process of the client.
#[test]
fn a_client_that_reads_no_question_holds_up_nobody() {
    let desk = form();
    let (end, waits) = listen(&desk);
    let pipe = join();
    let mute = full(&desk, Mute::by(pipe.clone(), pipe, end, Arc::clone(&waits)));
    stop(&desk);
    look(&desk);
    // Whenever it reads again, the answer comes in place of the question.
    let (said, Mute { from, to, end, .. }) = mute.answer();
    assert!(said.contains("Stopped by the person"), "{said}");
    drop((from, to));
    over(&end);

    let mut client = None;
    let starts = || {
        let me = std::env::current_exe().unwrap();
        let args = ["--ignored", "--exact", "reads_nothing_until_it_is_killed"];
        client = Some(Command::new(me).args(args).env("MUTE", "1").spawn().unwrap());
    };
    asks_with_no_room(&desk, starts, || until("the pipe is full", || stands(&waits)));
    client.unwrap().kill().unwrap();
    over(&end);
    look(&desk);
    assert!(desk.person.asked.lock().unwrap().is_empty() && desk.record().is_empty());
}

/// Not a test: the client, for the one above.
#[test]
#[ignore = "started by the other"]
fn reads_nothing_until_it_is_killed() {
    if std::env::var_os("MUTE").is_none() {
        return;
    }
    let (desk, pipe, (_never, end)) = (form(), join(), channel());
    let (mute, mut client) = (Mute::by(pipe.clone(), pipe, end, Waits::default()), desk.friend());
    mute.send(a_call(&mut client));
    // More than fits both ways. It is killed long before this ends.
    (0..1000).for_each(|_| mute.send(client.message("tools/list", json!({}))));
    pause(30_000);
}
