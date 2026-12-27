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
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_hands::Windows;

mod person;
mod stage;
use person::{click_in, last_input, press, shown, switch_to};
use stage::{Form, Nobody, open, wait};

fn pass(hands: &Windows, ms: u64) {
    let end = hands.now() + Duration::from_millis(ms);
    while hands.now() < end {
        std::thread::yield_now();
    }
}

/// They click in an app, and another comes forward with nobody touching anything.
fn scene(form: &Form, clicked: u64, comes: u64) {
    click_in(shown(clicked));
    wait(&form.hands, "the app they clicked in", || form.front() == Some(clicked));
    wait(&form.hands, "the other one", || {
        switch_to(shown(comes));
        form.front() == Some(comes)
    });
    pass(&form.hands, 100);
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
            wait(&form.hands, "what they chose", || form.front().is_some() && !person::switching());
            let first = form.front();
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
    let scene = || scene(&form, other, theirs);
    let sent = || {
        let (before, idle, from) = (last_input(), form.hands.person().idle, form.hands.now());
        let said = engine.act(&call, "Contract", &click).text;
        let person = form.hands.person();
        assert!(person.idle >= idle + form.hands.now().since(from) - Duration::from_millis(50), "{said}");
        assert_eq!(person.front.app, Some(theirs), "{said}");
        assert_eq!(form.front(), Some(theirs), "{said}");
        last_input() != before
    };
    scene();
    assert!(sent(), "the right is still there");
    // What they do next counts as ever.
    click_in(shown(other));
    wait(&form.hands, "the app they click in after it", || form.front() == Some(other));
    pass(700);
    assert_eq!(form.front(), Some(other), "they went there, and it was sent back");
    scene();
    click_in(shown(theirs));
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
    let mut wrong = Vec::new();
    for ended in [false, true] {
        for what in ["a click", "Alt+Tab", "a program they start", "a dialog of theirs"] {
            scene(&form, other, theirs);
            let before = last_input();
            if ended {
                let me = std::env::current_exe().unwrap();
                let args = ["--ignored", "--exact", "works_until_it_is_ended"];
                let mut works = Command::new(me).args(args).env("WORKS", "1").spawn().unwrap();
                wait(&form.hands, "the zero move", || last_input() != before);
                works.kill().and_then(|()| works.wait()).unwrap();
            } else {
                act();
                assert!(last_input() != before, "no zero move");
            }
            let came = match what {
                "a click" => {
                    click_in(shown(other));
                    pass(&form.hands, 700);
                    form.front() == Some(other)
                }
                "Alt+Tab" => {
                    press(VK_MENU, false);
                    press(VK_TAB, false);
                    press(VK_TAB, true);
                    wait(&form.hands, "the list of Alt+Tab", person::switching);
                    press(VK_MENU, true);
                    wait(&form.hands, "the choice", || form.front().is_some() && !person::switching());
                    let first = form.front();
                    pass(&form.hands, 700);
                    first != Some(theirs) && form.front() == first
                }
                _ => {
                    let (key, title) =
                        if what == "a dialog of theirs" { (VK_F6, "Dialog") } else { (VK_F5, "Started") };
                    click_in(shown(theirs));
                    pass(&form.hands, 100);
                    press(key, false);
                    press(key, true);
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
