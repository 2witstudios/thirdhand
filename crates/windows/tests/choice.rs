//! The person chooses a window with Alt+Tab just while the agent's app has the front: what they choose counts, and
//! nothing of ours comes in between. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use serde_json::json;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

mod person;
mod stage;
use person::{chosen, press, shown, switch_to, switching, tap};
use stage::{at_full, folder, open, wait};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Round {
    /// The agent's app is in front and thirdhand does nothing: what Windows alone makes of the same keys.
    Alone,
    /// The front is given back while the list is up, or just before.
    GivenBack,
    /// They leave the list with Escape, so what they had comes back.
    Escape,
    /// They hold the list open for five seconds, and steps that need the front go on.
    Long,
    /// They open the start menu instead, and type there.
    Start,
    /// They click on the taskbar where it is empty, and type.
    Taskbar,
    /// They open the start menu with a click and close it with another on the same button, and type then. On Windows
    /// 11 they are back in their app. On Server 2025 the taskbar keeps the front, and no app gets the key. Both are
    /// so without thirdhand too.
    Twice,
    /// The same with the Windows key.
    TwiceByKey,
    /// They click on the taskbar's button of the app that has the front. Windows puts that app away, or brings it
    /// forward if the front was given back before the taskbar came to the click.
    Button,
    /// The same with the Windows key and the number of that button.
    Number,
    /// They open the quick settings with a click and close them with another, which brings the lent app forward.
    Quick,
}
use Round::*;

/// The start menu and the search.
const MENU: &str = "Windows.UI.Core.CoreWindow";
const SETTINGS: &str = "ControlCenterWindow";

/// How many letters there are among the keys. The Windows key itself goes to the app in front as well, without
/// thirdhand too.
fn letters(books: &[String; 3]) -> [usize; 3] {
    let letter = |l: &&str| ["key 81", "key 90", "key 113", "key 122"].contains(l);
    books.each_ref().map(|b| b.lines().filter(letter).count())
}

/// Those, or the taskbar.
fn opened(kind: &str) -> bool {
    [MENU, "Shell_TrayWnd"].contains(&kind)
}

#[test]
#[ignore = "opens windows and takes the front"]
fn a_choice_goes_before_giving_back() {
    let folder = folder("choice");
    let mut form = open(&folder, 0, "form");
    let (theirs, lent) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let books = [form.book.with_extension("txt.keys"), folder.join("someone.txt"), folder.join("third.txt")];
    let third = Command::new(folder.join("Someone.exe")).arg(&books[2]).arg("front").spawn();
    form.apps.push(third.unwrap());
    let third = Some(u64::from(form.apps.last().unwrap().id()));
    wait(&form.hands, "the third app", || form.front() == third);
    let (engine, call) = at_full();
    let pass = |ms| {
        let end = form.hands.now() + Duration::from_millis(ms);
        while form.hands.now() < end {
            std::thread::yield_now();
        }
    };
    // Every key that any of the three apps got.
    let keys = || books.each_ref().map(|b| std::fs::read_to_string(b).unwrap_or_default());
    let key = json!({ "do": "press", "target": "space" });
    let short = json!([{ "do": "front" }, { "do": "wait", "target": "Never", "seconds": 1 }]);
    let front = json!([{ "do": "front" }]);
    let long = json!([{ "do": "front" }, key, key, key, key, key, key]);
    // The first one doesn't count: when the keys come just as the front changes, Windows brings no list the first
    // time, without thirdhand too, on 12 machines of 12.
    let rounds = [
        Alone, Alone, GivenBack, Alone, GivenBack, Long, Escape, Alone, GivenBack, Long, Escape, Alone,
        GivenBack, Start, Taskbar, Start, Taskbar, Twice, Button, Twice, Button, Quick, Button, Quick,
        Button, TwiceByKey, Number, TwiceByKey, Number, Number, Number, Number, Number, Number,
    ];
    let many = |kind| vec![kind; 102];
    let rounds = match std::env::var("CHOICE").as_deref() {
        Ok("Button") => many(Button),
        Ok("Number") => many(Number),
        Ok("TwiceByKey") => many(TwiceByKey),
        Ok("Start") => many(Start),
        Ok("Quick") => many(Quick),
        Ok("Escape") => [Alone].into_iter().chain(many(Escape)).collect(),
        Ok("GivenBack") => [Alone].into_iter().chain(many(GivenBack)).collect(),
        Ok("Twice") => many(Twice),
        Ok("Taskbar") => many(Taskbar),
        _ => rounds.to_vec(),
    };
    let (mut wrong, mut asked) = (Vec::new(), 0);
    for (n, round) in rounds.into_iter().enumerate() {
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            pass(20);
            form.front() == Some(theirs)
        });
        pass(1000);
        let before = keys();
        // In the last rounds they come a little later, as the front is just given back.
        let late = [0, 0, 10, 20][n / 2 % 4] * u64::from(n > 20);
        let spot = match round {
            Twice => person::on_the_taskbar("Start"),
            Button => person::on_the_taskbar("Contract"),
            Quick => person::on_the_taskbar("Network"),
            _ => (0, 0),
        };
        let number = if round == Number { person::number_on_the_taskbar("Contract") } else { VK_Q };
        let chooses = || {
            if [Start, Taskbar].contains(&round) {
                if round == Start {
                    tap(VK_LWIN)
                } else {
                    person::click_beside_the_apps()
                }
                wait(&form.hands, "what they opened", || opened(&person::kind_in_front()));
                for key in [VK_Z, VK_Q] {
                    pass(300);
                    tap(key);
                }
                return;
            }
            if [Twice, TwiceByKey, Button, Number, Quick].contains(&round) {
                pass(late);
                let go = || match round {
                    Number => {
                        press(VK_LWIN, false);
                        tap(number);
                        press(VK_LWIN, true);
                    }
                    TwiceByKey => tap(VK_LWIN),
                    _ => person::click(spot),
                };
                go();
                if ![Button, Number].contains(&round) {
                    let opens = if round != Quick { MENU } else { SETTINGS };
                    wait(&form.hands, "what they opened", || person::kind_in_front() == opens);
                    pass(700);
                    go();
                    wait(&form.hands, "its end", || person::kind_in_front() != opens);
                }
                pass(700);
                tap(VK_Q);
                return;
            }
            press(VK_MENU, false);
            for _ in 0..2 + n % 2 {
                tap(VK_TAB);
            }
        };
        let (mut stayed, mut said) = (true, String::new());
        let over = AtomicBool::new(false);
        std::thread::scope(|s| {
            // In every round they press the keys in the very moment the agent's app comes forward.
            let chose = s.spawn(|| {
                person::goes_first();
                while form.front() != Some(lent) && !over.load(SeqCst) {
                    std::hint::spin_loop();
                }
                let lent = !over.load(SeqCst);
                if lent {
                    chooses();
                }
                lent
            });
            if round == Alone {
                switch_to(shown(lent));
                pass(1000);
            } else {
                let steps = match round {
                    // More of them would fetch the app back that they put away.
                    Number => &front,
                    Long | Button => &long,
                    _ => &short,
                };
                said = engine.act(&call, "Contract", steps).text;
            }
            over.store(true, SeqCst);
            assert!(chose.join().unwrap(), "it was never in front: {said}");
        });
        pass(200);
        if [Start, Taskbar].contains(&round) {
            pass(1500);
            let (there, quiet) = (person::kind_in_front(), letters(&keys()) == letters(&before));
            // The start menu goes with Escape, the search in two steps. From the taskbar they go to their app.
            for _ in 0..3 {
                if round == Start && opened(&person::kind_in_front()) {
                    tap(VK_ESCAPE);
                    pass(500);
                }
            }
            if round == Taskbar {
                person::click_in(shown(theirs));
            }
            pass(700);
            let last = form.front();
            println!(
                "{n} {round:?}: {there:?} stayed, no app got a key {quiet}, then {last:?}; {theirs} is theirs, {lent} was lent. {said}"
            );
            if !opened(&there) || !quiet || last != Some(theirs) {
                wrong.push((n, round));
            }
            continue;
        }
        if [Twice, TwiceByKey, Button, Number, Quick].contains(&round) {
            pass(500);
            let (last, now) = (form.front(), keys());
            // Q as the key and as the letter. The agent's own keys are others.
            let count = |all: &String| all.lines().filter(|l| ["key 81", "key 113"].contains(l)).count();
            let got = [0, 1, 2].map(|n| count(&now[n]) > count(&before[n]));
            let away = person::minimised(shown(lent));
            println!(
                "{n} {round:?}: {last:?} is in front, minimised {away}, who got the key (lent, theirs, third): {got:?}; \
                 {theirs} is theirs, {lent} was lent. {said}"
            );
            person::put_back(shown(lent));
            let right = match (round, last) {
                (Button | Number, Some(app)) if app == lent => !away && got == [true, false, false],
                (Twice | TwiceByKey, _) if person::kind_in_front() == "Shell_TrayWnd" => got == [false; 3],
                (_, app) => {
                    app == Some(theirs)
                        && got == [false, true, false]
                        && away == [Button, Number].contains(&round)
                }
            };
            if !right {
                wrong.push((n, round));
            }
            continue;
        }
        let listed = switching();
        if round == Long {
            let (before, end) = (keys(), form.hands.now() + Duration::from_secs(5));
            std::thread::scope(|s| {
                let eyes = s.spawn(|| {
                    let mut stayed = true;
                    while form.hands.now() < end {
                        stayed &= switching();
                        std::thread::yield_now();
                    }
                    stayed
                });
                while form.hands.now() < end {
                    said = engine.act(&call, "Contract", &long).text;
                    asked += 1;
                    assert!(
                        !said.contains("confirmed: front"),
                        "it had the front while they were choosing: {said}"
                    );
                    std::thread::park_timeout(Duration::from_millis(50));
                }
                stayed = eyes.join().unwrap() && keys() == before;
            });
        }
        if round == Escape {
            tap(VK_ESCAPE);
        }
        press(VK_MENU, true);
        wait(&form.hands, "what they chose", || chosen().is_some());
        let first = chosen();
        pass(700);
        let last = form.front();
        println!(
            "{n} {round:?}: the list was up {listed}, stayed and no key went out {stayed}, {first:?} came, then \
             {last:?}; {theirs} is theirs, {lent} was lent. {said}"
        );
        let right =
            if round == Escape { last == Some(theirs) } else { first != Some(theirs) && last == first };
        // Alone only shows what Windows makes of the keys, and now and then it brings up no list: 1 of 132.
        if round == Alone && !listed {
            println!("{n}: Windows' own: it brought up no list, and nobody else did anything");
        }
        if n > 0 && (!(listed || round == Alone) || !stayed || !right) {
            wrong.push((n, round));
        }
    }
    println!("COUNT {} wrong", wrong.len());
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(std::env::var("CHOICE").is_ok() || asked > 0, "nothing ever asked for the front while they were choosing");
}

/// What they did while the front was lent ends with it: an app that comes by itself later goes back. If it comes just as
/// they did something, and nobody can tell what, it stays. Then it is theirs, also for the next app that is lent the front.
#[test]
#[ignore = "opens windows and takes the front"]
fn an_app_that_comes_later_wasnt_chosen() {
    let folder = folder("later");
    let form = open(&folder, 0, "form");
    let (theirs, lent) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let pass = |ms| {
        let end = form.hands.now() + Duration::from_millis(ms);
        while form.hands.now() < end {
            std::thread::yield_now();
        }
    };
    engine.look(&call, Some("Character Map"), None, None);
    let map = form.hands.find("Character Map").unwrap().run;
    let (front, tick) = (json!([{ "do": "front" }]), json!([{ "do": "click", "target": "News" }]));
    let menu = || person::kind_in_front() == MENU;
    // The menu closes, and not by a key of theirs: over an open one no app comes.
    let closes = || {
        for _ in 0..3 {
            if menu() {
                person::unseen(VK_ESCAPE);
                pass(150);
            }
        }
    };
    let types = |ms| {
        tap(VK_LWIN);
        wait(&form.hands, "the start menu", menu);
        pass(ms);
        tap(VK_Z);
    };
    let mut wrong = Vec::new();
    for (what, then, stays) in [
        ("their other app's button on the taskbar", 2000, map),
        ("their other app's button on the taskbar", 10_000, map),
        ("a letter in the start menu", 2000, theirs),
        ("a letter in the start menu", 200, lent),
        ("a letter in the start menu, opened as it was lent", 0, lent),
    ] {
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            pass(20);
            form.front() == Some(theirs)
        });
        pass(500);
        if then == 0 {
            std::thread::scope(|s| {
                s.spawn(|| {
                    person::goes_first();
                    while form.front() != Some(lent) {
                        std::hint::spin_loop();
                    }
                    types(300);
                    pass(100);
                    closes();
                });
                engine.act(&call, "Contract", &front);
            });
        } else {
            engine.act(&call, "Contract", &front);
            pass(1200);
            engine.act(&call, "Contract", &tick);
            if stays == map {
                person::click_on_the_taskbar("Character Map");
                wait(&form.hands, "their other app", || form.front() == Some(map));
            } else {
                types(700);
            }
            pass(then);
            if stays != map {
                closes();
            }
            if then > 1000 {
                // A step that has just worked in it is why it would be sent back.
                engine.act(&call, "Contract", &tick);
            }
            assert!(person::comes(shown(lent)), "Windows didn't let it come");
        }
        pass(1000);
        let (last, record) = (form.front(), form.hands.person().front.theirs);
        engine.act(&call, "Character Map", &front);
        pass(1000);
        let next = form.front();
        println!(
            "{what}, and {then} ms later it comes: {last:?} is in front, {record:?} is theirs by the record, and after the \
             next loan {next:?}; {theirs} was theirs, {map} their other, {lent} was lent"
        );
        if [last, record, next] != [Some(stays); 3] {
            wrong.push((what, then));
        }
        // Put away, it lies over nothing in the next round.
        person::put_away();
    }
    let _ = Command::new("taskkill").args(["/f", "/pid", &map.to_string()]).output();
    assert!(wrong.is_empty(), "{wrong:?}");
}
