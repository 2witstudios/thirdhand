//! A trial, and not for main: whether a key of the person's is lost, or only late, some 2 s after an app was sent back.
//! The rounds are those of `unreported.rs`, with the same times. `app/windows/suite/lost_key.py` starts it many times.
#![cfg(windows)]
#![allow(clippy::unwrap_used, dead_code)]

use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{GUITHREADINFO, GetGUIThreadInfo, PostThreadMessageW, WM_QUIT};

mod person;
mod stage;
use person::{click_in, ears, in_front, shown, tap, to_front, what, what_is_in_front};
use stage::{Form, at_full, folder, open};

/// A round is as in `unreported.rs`. After this a key that isn't there yet counts as late, and after the other as lost.
const IN_TIME: u64 = 200;
const LOST: u64 = 5000;

fn since_1970() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros()
}

/// The person does something, or an app comes by itself, in a program of its own. Gives what it printed after "at ".
fn person(does: &str) -> Option<u128> {
    let me = std::env::current_exe().unwrap();
    let args = ["--ignored", "--exact", "--nocapture", "as_the_person"];
    let done = Command::new(me).args(args).env("DOES", does).output().unwrap();
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    assert!(done.status.success(), "{does}: {said} {}", String::from_utf8_lossy(&done.stderr));
    let at = said.split("pressed at ").nth(1)?;
    at.split_whitespace().next()?.parse().ok()
}

fn pass(form: &Form, ms: u64) {
    let end = form.hands.now() + Duration::from_millis(ms);
    while form.hands.now() < end {
        std::thread::yield_now();
    }
}

/// Not a test: does what the other asks of the person, and of an app that comes forward by itself.
#[test]
#[ignore = "started by the other"]
fn as_the_person() {
    let Ok(does) = std::env::var("DOES") else { return };
    let Some((what, run)) = does.split_once(' ') else { return };
    match what {
        "clicks" => click_in(shown(run.parse().unwrap())),
        "types" => {
            println!("pressed at {}", since_1970());
            tap(VK_A);
        }
        // Nothing is pressed, though it says so.
        "forgets" => println!("pressed at {}", since_1970()),
        // Whoever sent the last input may come forward, and Shift calls no app.
        _ => {
            tap(VK_SHIFT);
            assert!(to_front(shown(run.parse().unwrap())), "Windows let no app come forward");
        }
    }
}

/// What has the cursor in the app in front.
fn cursor() -> String {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: the structure says its own size, and no thread means the one in front.
    let known = unsafe { GetGUIThreadInfo(0, &mut info) }.is_ok();
    format!(
        "known {known}, active {}, cursor in {}, flags {}",
        what(info.hwndActive),
        what(info.hwndFocus),
        info.flags.0
    )
}

/// Five rounds. `HOW`: "ever", "deaf" (nothing is reported to us from the first round on), "alone" (thirdhand does nothing and no app
/// comes: what is lost then is the machine's), and the planted "forgets" and "dawdles".
#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_after_an_app_was_sent_back() {
    let how = std::env::var("HOW").unwrap();
    let folder = folder("lost-key");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let step = || {
        let said = engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
        assert!(said.text.contains("1 confirmed"), "{}", said.text);
    };
    let book = folder.join("someone.txt");
    let lines = |file: &std::path::Path| std::fs::read_to_string(file).unwrap_or_default().lines().count();
    // Keys that went into the agent's app instead.
    let astray = form.book.with_extension("txt.keys");
    for round in 0..5 {
        // A key from the round before is told first: until it is, no step is done.
        if how != "alone" {
            engine.look(&call, Some("Contract"), None, None);
        }
        person(&format!("clicks {theirs}"));
        pass(&form, 1100);
        let (mut came, mut there) = (None, Duration::ZERO);
        if how == "alone" {
            pass(&form, 2800);
        } else {
            step();
            pass(&form, 300);
            if how == "deaf" && round == 0 {
                // SAFETY: the message carries nothing.
                unsafe { PostThreadMessageW(ears(), WM_QUIT, WPARAM(0), LPARAM(0)).unwrap() }
            }
            step();
            let comes = std::thread::spawn(move || person(&format!("comes {other}")));
            let began = form.hands.now();
            while form.hands.now() < began + Duration::from_secs(2) {
                let (now, is) = (form.hands.now(), in_front() == Some(other));
                came = came.or(is.then_some(now));
                if is {
                    there = now.since(came.unwrap());
                }
                std::thread::yield_now();
            }
            comes.join().unwrap();
        }
        let (before, strays, front, had) = (lines(&book), lines(&astray), what_is_in_front(), cursor());
        // The planted faults: a key that is never pressed, and one that comes a second after it was said to be.
        let does = if ["forgets", "dawdles"].contains(&how.as_str()) { "forgets" } else { "types" };
        let pressed = person(&format!("{does} something")).unwrap();
        let later = (how == "dawdles").then(|| {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(1));
                person("types something")
            })
        });
        pass(&form, IN_TIME);
        let in_time = lines(&book) > before;
        let mut trail = Vec::new();
        if !in_time {
            trail.push(format!("in front before: {front}; {had}; now: {}; {}", what_is_in_front(), cursor()));
            let end = form.hands.now() + Duration::from_millis(LOST - IN_TIME);
            while form.hands.now() < end && lines(&book) == before {
                std::thread::yield_now();
            }
        }
        let arrived = lines(&book) > before;
        if let Some(later) = later {
            later.join().unwrap();
        }
        // When the person's app wrote it down: the file's own time. It says nothing if no key came.
        let wrote = std::fs::metadata(&book).and_then(|m| m.modified()).ok();
        let wrote = wrote.and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map_or(0, |m| m.as_micros());
        let after = wrote.saturating_sub(pressed) / 1000;
        let kind = if in_time {
            "in time"
        } else if arrived {
            "LATE"
        } else {
            "LOST"
        };
        let went = lines(&astray) - strays;
        let after = if arrived { after.to_string() } else { "-".to_owned() };
        println!(
            "ROUND|{how}|{round}|{kind}|{after}|{}|{}|{went}|{}",
            there.as_millis(),
            came.is_some(),
            trail.join(" ")
        );
    }
    println!("BLOCK ENDED");
}
