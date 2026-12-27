//! What the person does goes before what we do: `cargo test -p windows-hands -- --ignored` on a machine
//! nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use engine::{Call, Engine, Limits};
use hands::Hands;
use hands::contract::Stage;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows_hands::Windows;

mod person;
mod stage;
use person::{chosen, click_in, in_front, last_input, press, shown, switch_to};
use stage::{Nobody, open, wait};

fn pass(hands: &Windows, ms: u64) {
    let end = hands.now() + Duration::from_millis(ms);
    while hands.now() < end {
        std::thread::yield_now();
    }
}

/// The person does something, in a program of its own. Windows takes whoever sent the last input for the one
/// that may bring windows forward: done from here it would be thirdhand that may.
fn person(does: &str) {
    let me = std::env::current_exe().unwrap();
    let done = Command::new(me).args(["--ignored", "--exact", "as_the_person"]).env("DOES", does).output();
    let done = done.unwrap();
    assert!(done.status.success(), "{does}: {}", String::from_utf8_lossy(&done.stdout));
}

/// What the tests below rest on, seen once in each: their input gives the right to come forward to the
/// program that sent it, and not to this one, where thirdhand is.
fn it_is_theirs(run: u64) {
    person(&format!("may {run}"));
    assert!(!person::may_come_forward(), "the person clicked, and it is thirdhand that may come forward");
}

/// Not a test: does what the others ask of the person.
#[test]
#[ignore = "started by the others"]
fn as_the_person() {
    let Ok(does) = std::env::var("DOES") else { return };
    let words: Vec<&str> = does.split(' ').collect();
    let run = |n: usize| words[n].parse::<u64>().unwrap();
    let hands = Windows::new();
    match words[0] {
        "clicks" => click_in(shown(run(1))),
        "may" => {
            click_in(shown(run(1)));
            wait(&hands, "the app they clicked in", || in_front() == Some(run(1)));
            assert!(person::may_come_forward(), "their click gave them no right to come forward");
        }
        // They click in an app, and another comes forward with nobody touching anything.
        "scene" => {
            click_in(shown(run(1)));
            wait(&hands, "the app they clicked in", || in_front() == Some(run(1)));
            wait(&hands, "the other one", || {
                switch_to(shown(run(2)));
                in_front() == Some(run(2))
            });
            pass(&hands, 100);
        }
        "presses" => {
            let key = VIRTUAL_KEY(u16::try_from(run(1)).unwrap());
            press(key, false);
            press(key, true);
        }
        "switches" => {
            press(VK_MENU, false);
            press(VK_TAB, false);
            press(VK_TAB, true);
            wait(&hands, "the list of Alt+Tab", person::switching);
            press(VK_MENU, true);
            wait(&hands, "the choice", || chosen().is_some());
        }
        "tidies" => person::put_away(),
        other => panic!("{other}"),
    }
}

/// Not a test: works in the form until it is ended, for the next one.
#[test]
#[ignore = "started by the next one"]
fn works_until_it_is_ended() {
    if std::env::var_os("WORKS").is_none() {
        return;
    }
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let full = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller: full, person: &Nobody, cancelled: &|| false };
    loop {
        engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
    }
}


/// What of the form came forward: how often, and the longest in ms.
fn watched<T>(run: u64, f: impl FnOnce() -> T) -> (T, usize, u128) {
    let on = std::sync::atomic::AtomicBool::new(true);
    std::thread::scope(|s| {
        let look = s.spawn(|| {
            let (mut times, mut longest, mut since) = (0, 0, None);
            while on.load(std::sync::atomic::Ordering::SeqCst) {
                if in_front() == Some(run) {
                    let from = *since.get_or_insert_with(|| {
                        times += 1;
                        std::time::Instant::now()
                    });
                    longest = longest.max(from.elapsed().as_micros());
                } else {
                    since = None;
                }
                std::thread::yield_now();
            }
            (times, longest)
        });
        let out = f();
        on.store(false, std::sync::atomic::Ordering::SeqCst);
        let (times, longest) = look.join().unwrap();
        (out, times, longest / 100)
    })
}

#[test]
#[ignore = "opens windows and takes the front"]
fn measure() {
    let folder = std::env::temp_dir().join(format!("thirdhand-hold-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let full = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller: full, person: &Nobody, cancelled: &|| false };
    let how = std::env::var("HOLD").unwrap_or_default();
    it_is_theirs(theirs);
    let steps = [
        ("checkbox", serde_json::json!([{ "do": "click", "target": "News" }])),
        ("button", serde_json::json!([{ "do": "click", "target": "Go" }])),
        ("field", serde_json::json!([{ "do": "type", "target": "Name", "text": "Ada" }])),
        ("pop-up", serde_json::json!([{ "do": "choose", "target": "Plan", "text": "Team" }])),
        ("menu", serde_json::json!([{ "do": "menu", "target": "File > Export > As text" }])),
        ("raises itself", serde_json::json!([{ "do": "click", "target": "Rise" }])),
    ];
    for right in [true, false] {
        for (name, step) in &steps {
            let mut all = Vec::new();
            for _ in 0..6 {
                if right { person(&format!("scene {other} {theirs}")) } else { person(&format!("clicks {theirs}")) }
                wait(&form.hands, "their app", || form.front() == Some(theirs));
                let (text, times, longest) = watched(other, || {
                    let text = engine.act(&call, "Contract", step).text;
                    pass(&form.hands, 500);
                    text
                });
                if text.contains("FAILED") { println!("{name}: {}", text.lines().take(3).collect::<Vec<_>>().join(" | ")) }
                all.push(format!("{times}x{}.{}ms", longest / 10, longest % 10));
            }
            println!("RESULT {how}, nobody {}; may come {right}; {name}: {}", std::env::var_os("NOBODY").is_some(), all.join(" "));
        }
    }
    if std::env::var_os("NOBODY").is_some() {
        return;
    }
    for what in ["click in the agent's app", "Alt+Tab", "a program they start", "a dialog of theirs", "ended, then it raises itself", "works on, and it raises itself"] {
        let mut all = Vec::new();
        for _ in 0..5 {
            person(&format!("scene {other} {theirs}"));
            let before = last_input();
            let me = std::env::current_exe().unwrap();
            let mut works = Command::new(me).args(["--ignored", "--exact", "works_until_it_is_ended"]).env("WORKS", "1").stdout(std::process::Stdio::null()).spawn().unwrap();
            let told = form.told().len();
            wait(&form.hands, "its first steps", || form.told().len() > told + 2);
            let zero = last_input() != before;
            let raises = || {
                // SAFETY: a message with numbers.
                unsafe { windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(shown(other)), 0x111, windows::Win32::Foundation::WPARAM(16), windows::Win32::Foundation::LPARAM(0)) }.unwrap();
            };
            let said = match what {
                "click in the agent's app" => {
                    person(&format!("clicks {other}"));
                    pass(&form.hands, 300);
                    let soon = form.front() == Some(other);
                    pass(&form.hands, 1000);
                    format!("{soon},{}", form.front() == Some(other))
                }
                "Alt+Tab" => {
                    person("switches");
                    let first = form.front();
                    pass(&form.hands, 1000);
                    let ok = first != Some(theirs) && form.front() == first;
                    person("tidies");
                    ok.to_string()
                }
                "a program they start" | "a dialog of theirs" => {
                    let (key, title) = if what.contains("dialog") { (VK_F6, "Dialog") } else { (VK_F5, "Started") };
                    person(&format!("clicks {theirs}"));
                    pass(&form.hands, 100);
                    person(&format!("presses {}", key.0));
                    pass(&form.hands, 2500);
                    let ok = person::title_in_front() == title;
                    person::close(title);
                    ok.to_string()
                }
                _ => {
                    if what.starts_with("ended") {
                        works.kill().and_then(|()| works.wait()).unwrap();
                    }
                    let held = person::is_held(shown(other));
                    let ((), times, longest) = watched(other, || {
                        raises();
                        pass(&form.hands, 600);
                    });
                    format!("marked {held} {times}x{}ms", longest / 10)
                }
            };
            let _ = works.kill().and_then(|()| works.wait());
            windows_hands::let_go();
            all.push(format!("[{said}{}]", if zero { "" } else { " no zero move" }));
        }
        println!("RESULT {how}; person; {what}: {}", all.join(" "));
    }
}
