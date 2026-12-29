//! Measured once, never merged: of what somebody types with ordinary pauses, how much is lost while an agent works.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_Q;

mod person;
mod stage;
use person::{shown, switch_to, tap};
use stage::{Form, at_full, folder, open, pass, wait};

fn got(form: &Form) -> [usize; 3] {
    let count = |book: std::path::PathBuf, key: &str| {
        std::fs::read_to_string(book).unwrap_or_default().lines().filter(|l| *l == key).count()
    };
    [
        count(form.book.with_extension("txt.keys"), "key 81"),
        count(form.book.with_file_name("someone.txt"), "key 113"),
        count(form.book.clone(), "Rise"),
    ]
}

#[test]
#[ignore = "opens windows and takes the front"]
fn rate() {
    let how = std::env::var("RATE").unwrap();
    let minutes: u64 = std::env::var("MINUTES").unwrap().parse().unwrap();
    let folder = folder("rate");
    let form = open(&folder, 0, "form");
    let theirs = form.front().unwrap();
    let (engine, call) = at_full();
    wait(&form.hands, "their app", || {
        switch_to(shown(theirs));
        pass(&form, 20);
        form.front() == Some(theirs)
    });
    let seed = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos() as u64;
    let over = AtomicBool::new(false);
    let steps = if how == "front" {
        json!([{ "do": "front" }])
    } else {
        json!([{ "do": "click", "target": "Rise" }])
    };
    let end = form.hands.now() + Duration::from_secs(60 * minutes);
    let (mut calls, mut done, mut told) = (0, 0, 0);
    let (typed, pauses, whole) = std::thread::scope(|s| {
        let person = s.spawn(|| {
            person::goes_first();
            let mut at = seed;
            let mut within = |from: u64, to: u64| {
                at = at.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                from + (at >> 33) % (to - from)
            };
            let (mut typed, mut pauses, mut whole) = (0usize, 0usize, 0u64);
            while form.hands.now() < end {
                tap(VK_Q);
                typed += 1;
                // A letter, the end of a word, and a thought.
                let rest = match within(0, 40) {
                    0 => within(1000, 4000),
                    1..=6 => within(250, 600),
                    _ => within(110, 260),
                };
                pauses += usize::from(rest >= 1000);
                whole += rest;
                pass(&form, rest);
            }
            over.store(true, SeqCst);
            (typed, pauses, whole)
        });
        while !over.load(SeqCst) {
            if how == "none" {
                pass(&form, 200);
                continue;
            }
            let said = engine.act(&call, "Contract", &steps).text;
            calls += 1;
            done += usize::from(!said.contains("FAILED"));
            told += said.matches("A key of the person's came").count();
            // An agent thinks between two calls.
            pass(&form, 700);
        }
        person.join().unwrap()
    });
    pass(&form, 500);
    let [app, own, rose] = got(&form);
    println!(
        "RATE {how}, seed {seed}: typed {typed} in {whole} ms, {pauses} pauses of 1 s or more; their app got {own}, the agent's {app}, nobody {}; the agent called {calls} times, {done} done, the app rose {rose} times; told {told} times",
        typed - own - app
    );
}
