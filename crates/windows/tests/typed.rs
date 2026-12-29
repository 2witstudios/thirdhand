//! A key of the person's that goes to the agent's app while that has their keyboard is told to the agent, and no other is.
//! What the two apps wrote down says where it went. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
//!
//! Six faults that must turn it red:
//! - `typed::pressed` does nothing.
//! - `typed::over` does nothing.
//! - A key counts for the moment it is heard, and not for its own time.
//! - Nothing begins for an app that comes by itself.
//! - An app that has ended is told before the key that isn't heard yet.
//! - Our own keys count.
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
use stage::{Form, at_full, folder, open, pass, unheard, wait};

const KEY_WENT: &str = "A key of the person's came";

/// How often each app got the letter: the agent's, theirs.
fn got(form: &Form) -> [usize; 2] {
    let count = |book: std::path::PathBuf, key: &str| {
        std::fs::read_to_string(book).unwrap_or_default().lines().filter(|l| *l == key).count()
    };
    // The first notes each key as it goes down, and the other the letters.
    [
        count(form.book.with_extension("txt.keys"), "key 81"),
        count(form.book.with_file_name("someone.txt"), "key 113"),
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
    let mut wrong = Vec::new();
    for round in 0..80 {
        let how = [
            "before",
            "during",
            "after",
            "at the end",
            "heard late",
            "it comes by itself",
            "in a list",
            "never",
        ][round % 8];
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            pass(&form, 20);
            form.front() == Some(theirs)
        });
        pass(&form, 1300);
        let was = got(&form);
        if how == "before" {
            tap(VK_Q);
        }
        let steps = match how {
            "it comes by itself" => json!([{ "do": "click", "target": "Rise" }]),
            "in a list" => {
                json!([{ "do": "choose", "target": "Plan", "text": if round % 16 < 8 { "Team" } else { "Free" } }])
            }
            "never" => json!([{ "do": "front" }, { "do": "press", "target": "space" }]),
            _ => front.clone(),
        };
        let over = AtomicBool::new(false);
        let does = || {
            std::thread::scope(|s| {
                let person = s.spawn(|| {
                    person::goes_first();
                    if how == "in a list" {
                        while !over.load(SeqCst) {
                            tap(VK_Q);
                            pass(&form, 10);
                        }
                    }
                    if ["during", "at the end", "heard late", "it comes by itself"].contains(&how) {
                        wait(&form.hands, "the agent's app", || form.front() == Some(lent));
                        if how == "at the end" {
                            wait(&form.hands, "their app again", || form.front() == Some(theirs));
                        }
                        tap(VK_Q);
                    }
                });
                let said = engine.act(&call, "Contract", &steps).text;
                over.store(true, SeqCst);
                person.join().unwrap();
                said
            })
        };
        let mut said = String::new();
        if how == "heard late" {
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
            tap(VK_Q);
        }
        pass(&form, 300);
        let next = engine.look(&call, Some("Contract"), None, None).text;
        let told = [&said, &next].map(|text| text.matches(KEY_WENT).count());
        let now = got(&form);
        let went = [now[0] - was[0], now[1] - was[1]];
        println!("{round}, {how}: the agent's app got {}, theirs {}, told {told:?}", went[0], went[1]);
        let right = match how {
            // Their app has it back, and Windows' time for the key is 16 ms wide.
            "at the end" => went[0] == 0 || told[0] + told[1] == 1,
            _ => told[0] + told[1] == usize::from(went[0] > 0),
        };
        // Else the round shows nothing.
        let shows = went[0] == usize::from(["during", "heard late", "it comes by itself"].contains(&how))
            && (went[1] > 0) == ["before", "after", "at the end", "in a list"].contains(&how)
            && !said.contains("FAILED");
        if !(right && shows) {
            println!("{said}\n{next}");
            wrong.push((round, how, went, told));
        }
    }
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
