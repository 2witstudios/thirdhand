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
use stage::{Nobody, open, wait};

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
    let pass = |ms| {
        let end = form.hands.now() + Duration::from_millis(ms);
        while form.hands.now() < end {
            std::thread::yield_now();
        }
    };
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
    let click = serde_json::json!([{ "do": "click", "target": "Before" }]);
    let pass = |ms| {
        let end = form.hands.now() + Duration::from_millis(ms);
        while form.hands.now() < end {
            std::thread::yield_now();
        }
    };
    // They clicked in the app, and another came forward with nobody touching anything.
    let scene = || {
        click_in(shown(other));
        wait(&form.hands, "the app they clicked in", || form.front() == Some(other));
        wait(&form.hands, "the other one", || {
            switch_to(shown(theirs));
            form.front() == Some(theirs)
        });
        pass(100);
    };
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
