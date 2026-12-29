//! What the person does goes before what we do: `cargo test -p windows-hands -- --ignored` on a machine
//! nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::process::Command;
use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, *};
use windows_hands::Windows;

mod person;
mod stage;
use person::{chosen, click_in, in_front, last_input, press, shown, switch_to, tap};
use stage::{at_full, at_work, folder, open, wait};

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
        "drags" => {
            person::hold_over(shown(run(1)), shown(run(2)));
            pass(&hands, 1300);
        }
        "drops" => person::drop_it(),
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
        // An app comes forward by itself: whoever sent the last input may do that, and Shift calls no app.
        "brings" => {
            tap(VK_SHIFT);
            assert!(person::to_front(shown(run(1))), "Windows let no app come forward");
        }
        "presses" => {
            let key = VIRTUAL_KEY(u16::try_from(run(1)).unwrap());
            tap(key);
        }
        "switches" => {
            press(VK_MENU, false);
            tap(VK_TAB);
            wait(&hands, "the list of Alt+Tab", person::switching);
            press(VK_MENU, true);
            wait(&hands, "the choice", || chosen().is_some());
        }
        // The keys are up again before any list can be seen.
        "taps" => {
            press(VK_MENU, false);
            tap(VK_TAB);
            press(VK_MENU, true);
        }
        "views" => {
            press(VK_LWIN, false);
            tap(VK_TAB);
            press(VK_LWIN, true);
            wait(&hands, "the view of all windows", person::switching);
            pass(&hands, 700);
            for key in [VK_RIGHT, VK_RETURN] {
                tap(key);
                pass(&hands, 100);
            }
        }
        "calls" => person::click_on_the_taskbar(words[1]),
        "tidies" => person::put_away(),
        other => panic!("{other}"),
    }
}

/// The one input of ours that goes to no window in front: a mouse move by nothing. It takes back the right
/// to come forward from an app that was just in front, and it is for that alone.
#[test]
#[ignore = "opens windows and takes the front"]
fn the_zero_move_is_only_for_someone_there() {
    let folder = folder("zero");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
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
    pass(30_500);
    assert!(!sent(), "nobody is there, and it keeps the screen from locking");
}

/// Not a test: works in the form until it is ended, for the next one.
#[test]
#[ignore = "started by the next one"]
fn works_until_it_is_ended() {
    if std::env::var_os("WORKS").is_none() {
        return;
    }
    let (engine, call) = at_full();
    loop {
        engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
    }
}

/// Windows come forward as ever for what the person does: right after a step with a zero move, when thirdhand
/// is ended right behind one, and while steps go on without a break.
#[test]
#[ignore = "opens windows and takes the front"]
fn after_it_the_person_goes_where_they_want() {
    let form = open(&folder("after"), 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let act =
        || engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }])).text;
    it_is_theirs(theirs);
    let mut wrong = Vec::new();
    let many = std::env::var_os("MANY").is_some();
    for when in if many {
        vec!["while it works on"]
    } else {
        vec!["after a step", "when it is ended", "while it works on"]
    } {
        for what in if many {
            vec!["a quick Alt+Tab"; 50]
        } else {
            vec![
                "a click",
                "Alt+Tab",
                "a quick Alt+Tab",
                "Win+Tab",
                "the taskbar",
                "a program they start",
                "a dialog of theirs",
            ]
        } {
            if many && (person::switching() || person::kind_in_front().starts_with("Xaml")) {
                println!("LIST LEFT OPEN by the round before: {}", person::what_is_in_front());
                tap(VK_ESCAPE);
                pass(&form.hands, 500);
            }
            person(&format!("scene {other} {theirs}"));
            let before = last_input();
            let mut works = None;
            if when == "after a step" {
                act();
                assert!(last_input() != before, "no zero move");
            } else {
                let on = at_work();
                wait(&form.hands, "the zero move", || last_input() != before);
                works = Some(on).filter(|_| when == "while it works on");
            }
            let came = match what {
                "a click" => {
                    person(&format!("clicks {other}"));
                    pass(&form.hands, 700);
                    form.front() == Some(other)
                }
                "Alt+Tab" | "a quick Alt+Tab" | "Win+Tab" | "the taskbar" => {
                    person::point_at(shown(other));
                    // What counts is settled here, before any key: something is in front, and no list is open.
                    let (open, nobody) = (person::switching(), in_front().is_none());
                    println!(
                        "BEFORE list open {open}, nobody in front {nobody}, {} in front",
                        person::what_is_in_front()
                    );
                    if open || nobody {
                        println!("LEFT OUT");
                    }
                    person(match what {
                        "Alt+Tab" => "switches",
                        "a quick Alt+Tab" => "taps",
                        "Win+Tab" => "views",
                        _ => "calls Contract",
                    });
                    pass(&form.hands, 1500);
                    let is = chosen();
                    // It may lie over the form, and the next click would land in it.
                    person("tidies");
                    println!("{is:?} is in front, {theirs} was theirs, {other} is the agent's");
                    is.is_some() && is != Some(theirs) && (what != "the taskbar" || is == Some(other))
                }
                _ => {
                    let (key, title) =
                        if what == "a dialog of theirs" { (VK_F6, "Dialog") } else { (VK_F5, "Started") };
                    person(&format!("clicks {theirs}"));
                    pass(&form.hands, 100);
                    person(&format!("presses {}", key.0));
                    if when == "after a step" {
                        act();
                    }
                    pass(&form.hands, 2500);
                    let came = person::title_in_front() == title;
                    person::close(title);
                    came
                }
            };
            drop(works);
            println!("{what}, {when}: it came forward: {came}");
            if !came {
                wrong.push(format!("{what}, {when}: in front {}", person::title_in_front()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Windows is asked to let no app come forward while a step is done if nobody is there, or the app was started
/// since they touched anything. What they do next ends that: here a key in their own app that starts a program,
/// which no click ends.
#[test]
#[ignore = "opens windows and takes the front"]
fn whoever_comes_back_finds_nothing_held() {
    // Only then is it granted while a program plays the person, and after a zero move.
    person("presses 16");
    let folder = folder("back");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let mut wrong = Vec::new();
    for (granted, ended) in [(true, true), (false, false), (false, true)] {
        let before = last_input();
        if !granted {
            person(&format!("scene {other} {theirs}"));
            pass(&form.hands, 30_500);
            // They clicked in this app last, so it may come forward, and it tries to. Nothing keeps the screen on.
            let (before, end) = (last_input(), form.hands.now() + Duration::from_millis(900));
            engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "Rise" }]));
            let mut came = false;
            while form.hands.now() < end {
                came |= form.front() == Some(other);
            }
            println!("nobody there, and it rose: in front {came}, input {}", last_input() != before);
            if came || last_input() != before {
                wrong.push(format!("nobody there: in front {came}"));
            }
        }
        let (told, on) = (form.told().len(), at_work());
        wait(&form.hands, "its steps", || form.told().len() > told + 3);
        assert!(!granted || last_input() != before, "no zero move, so nothing was held");
        assert!(form.front() == Some(theirs), "in front is {}", person::what_is_in_front());
        let on = Some(on).filter(|_| !ended);
        person(&format!("presses {}", VK_F5.0));
        pass(&form.hands, 2500);
        drop(on);
        let came = person::title_in_front() == "Started";
        println!("they start a program, granted {granted}, thirdhand ended {ended}: it came forward: {came}");
        if !came {
            wrong.push(format!("granted {granted}, ended {ended}: {}", person::what_is_in_front()));
        }
        person::close("Started");
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// An app that came forward by our doing, went back and has ended since isn't in front any more, whether or not
/// Windows reported all of that. What starts next is the person's, though they only pressed a key.
#[test]
#[ignore = "opens windows and takes the front"]
fn what_they_start_after_an_app_has_ended_stays() {
    let mut wrong = Vec::new();
    for (round, pause) in [0, 100, 400, 1000, 5000, 5000].into_iter().enumerate() {
        let folder = folder(&format!("ended{round}"));
        let mut form = open(&folder, 0, "form");
        let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
        person(&format!("scene {other} {theirs}"));
        wait(&form.hands, "the record", || form.hands.person().front.theirs == Some(theirs));
        // What they did for the scene is over.
        pass(&form.hands, 1100);
        let (engine, call) = at_full();
        engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
        let since = form.hands.person().front.since;
        person(&format!("brings {other}"));
        wait(&form.hands, "their app again", || {
            form.hands.person().front.since != since && form.front() == Some(theirs)
        });
        pass(&form.hands, pause);
        form.apps[0].kill().and_then(|()| form.apps[0].wait()).unwrap();
        pass(&form.hands, pause);
        person(&format!("presses {}", VK_F5.0));
        let (began, mut moves) = (form.hands.now(), vec![(0, person::title_in_front())]);
        while form.hands.now() < began + Duration::from_millis(3000) {
            let (is, at) = (person::title_in_front(), form.hands.now().since(began).as_millis());
            if moves.last().is_none_or(|m| m.1 != is) {
                moves.push((at, is));
            }
        }
        let told = std::fs::read_to_string(folder.join("someone.txt")).unwrap_or_default();
        println!("{pause} ms after an app ended they start a program: {moves:?}, their app: {told:?}");
        if moves.last().unwrap().1 != "Started" {
            wrong.push(format!("{pause} ms: {moves:?}, {:?}", form.hands.person()));
        }
        person::close("Started");
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Only what can bring an app forward says that they wanted it: a click or a key that changes windows, just
/// before. Their typing doesn't, nor does a click in their own window a while ago, though both show that they
/// are there. The record never takes the app for theirs meanwhile.
#[test]
#[ignore = "opens windows and takes the front"]
fn an_app_comes_to_stay_only_if_they_called_it() {
    let folder = folder("called");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let act =
        || engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }])).text;
    let mut wrong = Vec::new();
    for (what, stays) in [
        ("nothing", false),
        ("a click a while ago", false),
        ("a letter", false),
        ("a click in it", true),
        // Up to 70 ms are waited for a click that we may not have heard of yet. Then it goes back all the same.
        ("they drag something of their own over it", false),
        ("a step's click in it, under their pointer", false),
    ] {
        person(&format!("scene {other} {theirs}"));
        wait(&form.hands, "the record", || form.hands.person().front.theirs == Some(theirs));
        // What they did for the scene is over.
        pass(&form.hands, 1100);
        act();
        match what {
            "a click a while ago" => {
                person(&format!("clicks {theirs}"));
                pass(&form.hands, 1300);
            }
            "a letter" => person("presses 65"),
            "a click in it" => person(&format!("clicks {other}")),
            "they drag something of their own over it" => person(&format!("drags {theirs} {other}")),
            "a step's click in it, under their pointer" => {
                person::point_at(shown(other));
                act();
            }
            _ => {}
        }
        let since = form.hands.person().front.since;
        switch_to(shown(other));
        let (mut came, mut taken) = (form.front() == Some(other), false);
        let end = form.hands.now() + Duration::from_millis(700);
        while form.hands.now() < end {
            let front = form.hands.person().front;
            // It can be there and back before this looks.
            came |= form.front() == Some(other) || front.since != since;
            taken |= front.theirs == Some(other);
        }
        let is = form.front();
        if what.contains("drag") {
            person("drops");
        }
        println!(
            "{what}: it came {came}, was taken for theirs {taken}, {other} is the agent's, in front {is:?}"
        );
        if !came || taken != stays || (is == Some(other)) != stays {
            wrong.push(what);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

fn rest(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn soon(what: &str, done: impl Fn() -> bool) {
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(std::time::Instant::now() < end, "{what}: {}", person::what_is_in_front());
        std::thread::yield_now();
    }
}

/// Not a test: the person, in a program that has nothing of thirdhand's running.
#[test]
#[ignore = "started by the next one"]
fn as_the_person_alone() {
    let Ok(does) = std::env::var("DOES") else { return };
    let words: Vec<&str> = does.split(' ').collect();
    let run = |n: usize| words[n].parse::<u64>().unwrap();
    match words[0] {
        "scene" => {
            click_in(shown(run(1)));
            soon("the app they clicked in", || in_front() == Some(run(1)));
            soon("the other one", || {
                switch_to(shown(run(2)));
                in_front() == Some(run(2))
            });
            rest(100);
        }
        "taps" => {
            press(VK_MENU, false);
            tap(VK_TAB);
            press(VK_MENU, true);
        }
        _ => person::put_away(),
    }
}

/// The same rounds with no thirdhand running at all.
#[test]
#[ignore = "measuring"]
fn without_thirdhand() {
    let person = |does: &str| {
        let me = std::env::current_exe().unwrap();
        let args = ["--ignored", "--exact", "as_the_person_alone"];
        let done = Command::new(me).args(args).env("DOES", does).output().unwrap();
        assert!(done.status.success(), "{does}: {}", String::from_utf8_lossy(&done.stdout));
    };
    let folder = folder("without");
    person::put_away();
    let mut apps = Vec::new();
    for (name, book, how) in [("Contract.exe", "0.txt", "form"), ("Someone.exe", "someone.txt", "front")] {
        let to = folder.join(name);
        std::fs::copy(env!("CARGO_BIN_EXE_contract-form"), &to).unwrap();
        let app = Command::new(to).arg(folder.join(book)).arg(how).spawn().unwrap();
        let run = u64::from(app.id());
        apps.push(app);
        soon("its window", || person::if_shown(run).is_some_and(person::answers));
    }
    let (other, theirs) = (u64::from(apps[0].id()), u64::from(apps[1].id()));
    rest(1000);
    for _ in 0..50 {
        if person::switching() || person::kind_in_front().starts_with("Xaml") {
            println!("LIST LEFT OPEN by the round before: {}", person::what_is_in_front());
            tap(VK_ESCAPE);
            rest(500);
        }
        person(&format!("scene {other} {theirs}"));
        // As long as thirdhand needs to start and do its first step.
        rest(500);
        person::point_at(shown(other));
        let (open, nobody) = (person::switching(), in_front().is_none());
        println!(
            "BEFORE list open {open}, nobody in front {nobody}, {} in front",
            person::what_is_in_front()
        );
        if open || nobody {
            println!("LEFT OUT");
        }
        person("taps");
        rest(1500);
        let is = chosen();
        person("tidies");
        println!("{is:?} is in front, {theirs} was theirs, {other} is the agent's");
        println!(
            "a quick Alt+Tab, while it works on: it came forward: {}",
            is.is_some() && is != Some(theirs)
        );
    }
    for mut app in apps {
        app.kill().and_then(|()| app.wait()).unwrap();
    }
}
