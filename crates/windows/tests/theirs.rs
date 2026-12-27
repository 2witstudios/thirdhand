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

/// The front goes back just while the person holds Alt+Tab to choose another window: what they choose counts.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_choice_goes_before_giving_back() {
    let folder = std::env::temp_dir().join(format!("thirdhand-choice-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut form = open(&folder, 0, "form");
    let (theirs, lent) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let third = Command::new(folder.join("Someone.exe")).arg(folder.join("third.txt")).arg("front").spawn();
    form.apps.push(third.unwrap());
    let third = Some(u64::from(form.apps.last().unwrap().id()));
    wait(&form.hands, "the third app", || form.front() == third);
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let full = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller: full, person: &Nobody, cancelled: &|| false };
    let pass = |ms| pass(&form.hands, ms);
    let steps = serde_json::json!([{ "do": "front" }, { "do": "wait", "target": "Never", "seconds": 1 }]);
    let mut elsewhere = 0;
    for n in 0..6 {
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            form.front() == Some(theirs)
        });
        pass(1000);
        std::thread::scope(|s| {
            s.spawn(|| {
                wait(&form.hands, "the app it is lent to", || form.front() == Some(lent));
                press(VK_MENU, false);
                for _ in 0..1 + n % 3 {
                    press(VK_TAB, false);
                    press(VK_TAB, true);
                }
            });
            let said = engine.act(&call, "Contract", &steps).text;
            pass(200);
            press(VK_MENU, true);
            wait(&form.hands, "what they chose", || chosen().is_some());
            let first = chosen();
            pass(700);
            println!("chosen: {first:?}; {theirs} is theirs, {lent} was lent the front, {third:?} the third");
            assert!(form.front() == first, "it didn't stay: {:?}. {said}", form.front());
            elsewhere += usize::from(first != Some(theirs));
        });
    }
    // Which one Alt+Tab picks can't be asked, and seldom it is the one the front goes back to. If that went
    // before their choice, it would be so each time.
    assert!(elsewhere > 3, "only {elsewhere} of 6 stood");
}

/// The one input of ours that goes to no window in front: a mouse move by nothing. It takes back the right
/// to come forward from an app that was just in front, and it is for that alone.
#[test]
#[ignore = "opens windows and takes the front"]
fn the_zero_move_is_only_for_someone_there() {
    let folder = std::env::temp_dir().join(format!("thirdhand-zero-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let full = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller: full, person: &Nobody, cancelled: &|| false };
    let click = serde_json::json!([{ "do": "click", "target": "News" }]);
    let pass = |ms| pass(&form.hands, ms);
    it_is_theirs(theirs);
    let scene = || person(&format!("scene {other} {theirs}"));
    let sent = || {
        let (before, idle, from) = (last_input(), form.hands.person().idle, form.hands.now());
        let said = engine.act(&call, "Contract", &click).text;
        let now = form.hands.person();
        assert!(now.idle >= idle + form.hands.now().since(from) - Duration::from_millis(50), "{said}");
        let title = person::title_in_front();
        assert_eq!(
            now.front.app,
            Some(theirs),
            "{other} is the agent's, in front {title:?}: {:?}. {said}",
            now.front
        );
        assert_eq!(form.front(), Some(theirs), "{other} is the agent's, in front {title:?}. {said}");
        last_input() != before
    };
    scene();
    assert!(sent(), "the right is still there");
    // What they do next counts as ever.
    person(&format!("clicks {other}"));
    wait(&form.hands, "the app they click in after it", || form.front() == Some(other));
    pass(700);
    assert_eq!(form.front(), Some(other), "they went there, and it was sent back");
    scene();
    person(&format!("clicks {theirs}"));
    pass(100);
    assert!(!sent(), "they have clicked elsewhere since, so there is nothing to take back");
    scene();
    pass(5500);
    assert!(!sent(), "nobody is there, and it keeps the screen from locking");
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

/// After the zero move, also when thirdhand is ended right behind it, windows come forward as ever for what
/// the person does.
#[test]
#[ignore = "opens windows and takes the front"]
fn after_it_the_person_goes_where_they_want() {
    let folder = std::env::temp_dir().join(format!("thirdhand-after-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let full = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller: full, person: &Nobody, cancelled: &|| false };
    let act =
        || engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }])).text;
    it_is_theirs(theirs);
    let mut wrong = Vec::new();
    for ended in [false, true] {
        for what in ["a click", "Alt+Tab", "a program they start", "a dialog of theirs"] {
            person(&format!("scene {other} {theirs}"));
            let before = last_input();
            if ended {
                let me = std::env::current_exe().unwrap();
                let args = ["--ignored", "--exact", "works_until_it_is_ended"];
                let mut works = Command::new(me).args(args).env("WORKS", "1").spawn().unwrap();
                wait(&form.hands, "the zero move", || last_input() != before);
                // At the worst moment: with the window kept from coming forward, by a mark that stays on it.
                wait(&form.hands, "the mark", || person::is_held(shown(other)));
                works.kill().and_then(|()| works.wait()).unwrap();
                assert!(person::is_held(shown(other)), "it was to be ended while the window is held");
                // This is what `thirdhand mcp` does when the process that stays has gone.
                windows_hands::let_go();
                assert!(!person::is_held(shown(other)), "the mark is still there");
            } else {
                act();
                assert!(last_input() != before, "no zero move");
            }
            let came = match what {
                "a click" => {
                    person(&format!("clicks {other}"));
                    pass(&form.hands, 700);
                    form.front() == Some(other)
                }
                "Alt+Tab" => {
                    person("switches");
                    let first = form.front();
                    pass(&form.hands, 700);
                    let stayed = first != Some(theirs) && form.front() == first;
                    // It may lie over the form, and the next click would land in it.
                    person("tidies");
                    stayed
                }
                _ => {
                    let (key, title) =
                        if what == "a dialog of theirs" { (VK_F6, "Dialog") } else { (VK_F5, "Started") };
                    person(&format!("clicks {theirs}"));
                    pass(&form.hands, 100);
                    person(&format!("presses {}", key.0));
                    if !ended {
                        act();
                    }
                    pass(&form.hands, 2500);
                    let came = person::title_in_front() == title;
                    person::close(title);
                    came
                }
            };
            println!("{what}, thirdhand ended: {ended}: it came forward: {came}");
            if !came {
                wrong.push(format!("{what}, ended {ended}: in front {}", person::title_in_front()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
