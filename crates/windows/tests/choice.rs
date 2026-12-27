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
    /// They open the start menu with a click and close it with another on the same button, and type then.
    Twice,
    /// They click on the button of the app that has the front.
    Button,
    TwiceAlone,
    ButtonAlone,
    ButtonLater,
    ButtonLaterAlone,
}
use Round::*;
const MINE: [Round; 6] = [Twice, Button, TwiceAlone, ButtonAlone, ButtonLater, ButtonLaterAlone];

/// The start menu and the search.
const MENU: &str = "Windows.UI.Core.CoreWindow";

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
    let books = [form.book.clone(), folder.join("someone.txt"), folder.join("third.txt")];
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
    let long = json!([{ "do": "front" }, key, key, key, key, key, key]);
    // The first one doesn't count: when the keys come just as the front changes, Windows brings no list the first
    // time, without thirdhand too, on 12 machines of 12.
    let rounds = [Alone, Twice, TwiceAlone, Button, ButtonAlone, ButtonLater, ButtonLaterAlone, Twice, TwiceAlone, Button, ButtonAlone, ButtonLater, ButtonLaterAlone];
    let (mut wrong, mut asked) = (Vec::new(), 0);
    for (n, round) in rounds.into_iter().enumerate() {
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            form.front() == Some(theirs)
        });
        pass(1000);
        let before = keys();
        let spot = match round {
            Twice | TwiceAlone => person::on_the_taskbar("Start"),
            Button | ButtonAlone | ButtonLater | ButtonLaterAlone => person::on_the_taskbar("Contract"),
            _ => (0, 0),
        };
        let begun = std::sync::Mutex::new(Vec::<(i128, String)>::new());
        let at = std::time::Instant::now();
        let note = |what: &str| begun.lock().unwrap().push((at.elapsed().as_millis() as i128, what.to_owned()));
        let ended = AtomicBool::new(false);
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
            if MINE.contains(&round) {
                if [ButtonLater, ButtonLaterAlone].contains(&round) { pass(500) }
                note("click");
                person::click(spot);
                if [Twice, TwiceAlone].contains(&round) {
                    wait(&form.hands, "the start menu", || person::kind_in_front() == MENU);
                    pass(700);
                    note("click");
                    person::click(spot);
                    wait(&form.hands, "the end of the start menu", || person::kind_in_front() != MENU);
                }
                pass(700);
                note("key");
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
            let there = shown(lent).0 as isize;
            s.spawn(|| {
                let mut last = String::new();
                while !ended.load(SeqCst) {
                    let who = match form.front() { Some(x) if x == theirs => "THEIRS".to_owned(), Some(x) if x == lent => "LENT".to_owned(), Some(x) if Some(x) == third => "THIRD".to_owned(), x => format!("{x:?}") };
                    let now = format!("{who} {} min {}", person::kind_in_front(), person::minimised(windows::Win32::Foundation::HWND(there as _)));
                    if now != last { note(&now); last = now; }
                    std::thread::park_timeout(Duration::from_millis(1));
                }
            });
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
            if [Alone, TwiceAlone, ButtonAlone, ButtonLaterAlone].contains(&round) {
                switch_to(shown(lent));
                pass(3000);
            } else {
                said = engine
                    .act(&call, "Contract", if [Long, Button, ButtonLater].contains(&round) { &long } else { &short })
                    .text;
            }
            over.store(true, SeqCst);
            let end = std::time::Instant::now();
            while end.elapsed() < Duration::from_millis(3000) { std::thread::park_timeout(Duration::from_millis(20)); }
            ended.store(true, SeqCst);
            assert!(chose.join().unwrap(), "it was never in front: {said}");
        });
        pass(200);
        if [Start, Taskbar].contains(&round) {
            pass(1500);
            let (there, quiet) = (person::kind_in_front(), keys() == before);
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
        if MINE.contains(&round) {
            pass(500);
            let (last, now) = (form.front(), keys());
            let got = [0, 1, 2].map(|n| now[n].len() > before[n].len());
            println!("TIME {n} {round:?} {got:?} {:?}", begun.lock().unwrap());
            println!(
                "{n} {round:?}: {last:?} is in front, minimised {}, who got the key (lent, theirs, third): {got:?}; \
                 {theirs} is theirs, {lent} was lent. {said}",
                person::minimised(shown(lent))
            );
            person::put_back(shown(lent));
            if last != Some(theirs) || got != [false, true, false] {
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
        if n > 0 && (!listed || !stayed || !right) {
            wrong.push((n, round));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(asked > 0, "nothing ever asked for the front while they were choosing");
}
