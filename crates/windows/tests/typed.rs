//! A key of the person's that doesn't reach their own app as the agent's has their keyboard is told to the agent, and no other is.
//! What the two apps wrote down says where it went. It isn't always the agent's app: if the front goes back before that has fetched
//! the key, Windows drops it, and nobody gets it. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
//!
//! Eight faults that must turn it red:
//! - `typed::pressed` does nothing.
//! - `typed::over` does nothing.
//! - A key counts for the moment it is heard, and not for its own time.
//! - Nothing begins for an app that comes by itself.
//! - Nothing begins as long as a click in the app that came may still be heard of.
//! - If the app was seen before Windows' report of it, it counts from then.
//! - What was heard of an app is dropped once that has ended.
//! - Our own keys count.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_Q;

mod person;
mod stage;
use person::{shown, switch_to, tap};
use stage::{Form, at_full, folder, open, pass, unheard, wait};

const KEY_WENT: &str = "A key of the person's came";

/// The rounds in which they type while the agent's app has their keyboard.
const LENT: [&str; 6] = [
    "during",
    "heard late",
    "it comes by itself",
    "it comes by itself, heard late",
    "it comes under the pointer",
    "it comes under the pointer and goes, heard late",
];

/// How often each app got the letter: the agent's, theirs. And how often the agent's got the agent's own key, Ctrl+E.
fn got(form: &Form) -> [usize; 3] {
    let count = |book: std::path::PathBuf, key: &str| {
        std::fs::read_to_string(book).unwrap_or_default().lines().filter(|l| *l == key).count()
    };
    // The first notes each key as it goes down, and the other the letters.
    [
        count(form.book.with_extension("txt.keys"), "key 81"),
        count(form.book.with_file_name("someone.txt"), "key 113"),
        count(form.book.with_extension("txt.keys"), "key 69"),
    ]
}

#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_that_went_to_the_agents_app_is_told() {
    let folder = folder("typed");
    let mut form = open(&folder, 0, "form");
    let (theirs, lent) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let front = json!([{ "do": "front" }]);
    let (mut wrong, mut lost, mut there) = (Vec::new(), [0; 6], 0);
    for round in 0..96 {
        let how = [
            "before",
            "during",
            "after",
            "at the end",
            "heard late",
            "it comes by itself",
            "it comes under the pointer",
            "in a list",
            "it comes under the pointer",
            "it comes by itself, heard late",
            "it comes under the pointer and goes, heard late",
            "never",
        ][round % 12];
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            pass(&form, 20);
            form.front() == Some(theirs)
        });
        // With the pointer over the app they may have clicked in it. If a key of theirs isn't heard yet as it comes, that is waited for.
        person::point_at(shown(if how.contains("under the pointer") { lent } else { theirs }));
        pass(&form, 1300);
        let was = got(&form);
        let typed = AtomicUsize::new(0);
        let types = || {
            tap(VK_Q);
            typed.fetch_add(1, SeqCst);
        };
        if how == "before" {
            types();
        }
        let steps = match how {
            _ if how.starts_with("it comes") => json!([{ "do": "click", "target": "Rise" }]),
            "in a list" => {
                json!([{ "do": "choose", "target": "Plan", "text": if round % 24 < 12 { "Team" } else { "Free" } }])
            }
            "never" => json!([{ "do": "press", "target": "ctrl+e" }]),
            _ => front.clone(),
        };
        let over = AtomicBool::new(false);
        let does = || {
            std::thread::scope(|s| {
                let person = s.spawn(|| {
                    person::goes_first();
                    if how == "in a list" {
                        while !over.load(SeqCst) {
                            types();
                            pass(&form, 10);
                        }
                    }
                    if LENT.contains(&how) || how == "at the end" {
                        wait(&form.hands, "the agent's app", || form.front() == Some(lent));
                        if how == "at the end" {
                            wait(&form.hands, "their app again", || form.front() == Some(theirs));
                        }
                        types();
                        if how.contains("goes") {
                            // Somebody looks who is in front. If nobody does, the key goes untold: see the top of typed.rs.
                            form.hands.person();
                            // Before the wait for a click in it is over.
                            pass(&form, 40);
                            switch_to(shown(theirs));
                        }
                    }
                });
                let said = engine.act(&call, "Contract", &steps).text;
                over.store(true, SeqCst);
                person.join().unwrap();
                said
            })
        };
        let mut said = String::new();
        if how.ends_with("heard late") {
            unheard(&form.hands, || {
                said = does();
                pass(&form, 50);
            });
        } else {
            said = does();
        }
        wait(&form.hands, "their app again", || form.front() == Some(theirs));
        if how == "after" {
            pass(&form, 40);
            types();
        }
        pass(&form, 300);
        let next = engine.look(&call, Some("Contract"), None, None).text;
        let told = [&said, &next].map(|text| text.matches(KEY_WENT).count());
        let now = got(&form);
        let [app, own, ours] = [0, 1, 2].map(|i| now[i] - was[i]);
        let typed = typed.into_inner();
        println!("{round}, {how}: typed {typed}, the agent's app got {app}, theirs {own}, told {told:?}");
        // Windows' time for a key is 16 ms wide, so one that their app got right at the end can be told too.
        let near = own == typed && (LENT.contains(&how) || how == "at the end");
        let right = told[0] + told[1] == usize::from(own < typed) || near && told[0] + told[1] == 1;
        // Else the round shows nothing.
        let empty = (own < typed && !LENT.contains(&how))
            || said.contains("FAILED")
            || ours != usize::from(how == "never");
        if !right || empty {
            println!("{said}\n{next}");
            wrong.push((round, how, typed, [app, own, ours], told));
        }
        if let Some(way) = LENT.iter().position(|way| *way == how) {
            lost[way] += usize::from(own < typed);
            there += app;
        }
    }
    // Most were typed in time, and at least one reached the agent's app.
    assert!(lost.iter().all(|n| *n > 5) && there > 0, "{lost:?}, {there}");
    assert!(wrong.is_empty(), "{wrong:?}");
    // One that ends the app is told too, though we hear of it later than of the end.
    pass(&form, 1300);
    let (hands, app) = (&form.hands, &mut form.apps[0]);
    let held = AtomicBool::new(false);
    let said = std::thread::scope(|s| {
        s.spawn(|| {
            unheard(hands, || {
                held.store(true, SeqCst);
                wait(hands, "the agent's app", || person::in_front() == Some(lent));
                tap(VK_Q);
                app.kill().unwrap();
                app.wait().unwrap();
                let end = hands.now() + Duration::from_millis(30);
                while hands.now() < end {
                    std::thread::yield_now();
                }
            });
        });
        wait(hands, "a deaf thirdhand", || held.load(SeqCst));
        engine.act(&call, "Contract", &front).text
    });
    let next = engine.look(&call, Some("Contract"), None, None).text;
    println!("ended: {said}\n{next}");
    assert_eq!([&said, &next].map(|text| text.matches(KEY_WENT).count()).iter().sum::<usize>(), 1);
}
