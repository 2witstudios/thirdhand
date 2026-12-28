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
    /// They click on the taskbar's button of the app that has the front. Windows puts that app away, or brings it
    /// forward if the front was given back before the taskbar came to the click.
    Button,
    /// They open the quick settings and close them with a second click.
    Quick,
}
use Round::*;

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
    let long = json!([{ "do": "front" }, key, key, key, key, key, key]);
    // The first one doesn't count: when the keys come just as the front changes, Windows brings no list the first
    // time, without thirdhand too, on 12 machines of 12.
    let kind = match std::env::var("CHOICE").unwrap().as_str() {
        "GivenBack" => GivenBack,
        "Start" => Start,
        "Quick" => Quick,
        "Twice" => Twice,
        _ => Button,
    };
    let count: usize = std::env::var("ROUNDS").unwrap().parse().unwrap();
    let mix =
        [GivenBack, Alone, GivenBack, Long, Escape, Alone, GivenBack, Start, Taskbar, Start, Twice, Button];
    let rounds: Vec<Round> = if std::env::var("CHOICE").unwrap() == "Mix" {
        [Alone, Alone].into_iter().chain(mix.into_iter().cycle()).take(count).collect()
    } else {
        [Alone, Alone].into_iter().chain(std::iter::repeat_n(kind, count - 2)).collect()
    };
    let ended = std::sync::Arc::new(AtomicBool::new(false));
    std::thread::spawn({
        let ended = ended.clone();
        let clock = windows_hands::Windows::new();
        move || {
            let mut last = String::new();
            while !ended.load(SeqCst) {
                let now = format!("{:?} {}", person::in_front(), person::kind_in_front());
                if now != last {
                    eprintln!("{:.6}   front {now}", clock.now().0.as_secs_f64());
                    last = now;
                }
                std::thread::yield_now();
            }
        }
    });
    let unopened = AtomicBool::new(false);
    let (mut wrong, mut asked) = (Vec::new(), 0);
    for (n, round) in rounds.into_iter().enumerate() {
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            form.front() == Some(theirs)
        });
        pass(1000);
        // Half of them at once, as the test does; the others some ms later.
        let late = if n % 2 == 0 { 0 } else { [5, 10, 15, 20, 30, 45, 60, 90][n / 2 % 8] };
        eprintln!("ROUND {n} {round:?} {late} ms");
        unopened.store(false, SeqCst);
        let before = keys();
        let spot = match round {
            Twice => person::on_the_taskbar("Start"),
            Button => person::on_the_taskbar("Contract"),
            Quick => person::on_the_taskbar("Network"),
            _ => (0, 0),
        };
        let chooses = || {
            if [Start, Taskbar].contains(&round) {
                if round == Start {
                    tap(VK_LWIN)
                } else {
                    person::click_beside_the_apps()
                }
                let end = form.hands.now() + Duration::from_secs(2);
                while !opened(&person::kind_in_front()) {
                    if form.hands.now() > end {
                        unopened.store(true, SeqCst);
                        return;
                    }
                    std::thread::yield_now();
                }
                for key in [VK_Z, VK_Q] {
                    pass(300);
                    tap(key);
                }
                return;
            }
            if [Twice, Button, Quick].contains(&round) {
                person::click(spot);
                if round != Button {
                    let open = if round == Twice { MENU } else { "ControlCenterWindow" };
                    let until = |what: &dyn Fn() -> bool| {
                        let end = form.hands.now() + Duration::from_secs(2);
                        while !what() && form.hands.now() < end {
                            std::thread::yield_now();
                        }
                        unopened.fetch_or(!what(), SeqCst);
                    };
                    until(&|| person::kind_in_front() == open);
                    pass(700);
                    person::click(spot);
                    until(&|| person::kind_in_front() != open);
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
                    pass(late);
                    eprintln!("{:.6}   they act", form.hands.now().0.as_secs_f64());
                    chooses();
                }
                lent
            });
            if round == Alone {
                switch_to(shown(lent));
                pass(1000);
            } else {
                said = engine
                    .act(&call, "Contract", if [Long, Button].contains(&round) { &long } else { &short })
                    .text;
            }
            over.store(true, SeqCst);
            if !chose.join().unwrap() {
                println!("{n} never in front: {said}");
            }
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
            if unopened.load(SeqCst) {
                println!("{n} never opened");
            }
            println!(
                "{n} {round:?}: {there:?} stayed, no app got a key {quiet}, then {last:?}; {theirs} is theirs, {lent} was lent. {said}"
            );
            if !quiet {
                let now = keys();
                for (book, (was, is)) in before.iter().zip(&now).enumerate() {
                    println!("{n} keys in {book}: {:?}", is.strip_prefix(was.as_str()));
                }
            }
            if !opened(&there) || !quiet || last != Some(theirs) {
                {
                    println!("WRONG {n} {round:?} {late}");
                    wrong.push((n, round, late));
                }
            }
            continue;
        }
        if [Twice, Button, Quick].contains(&round) {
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
            if unopened.load(SeqCst) {
                println!("{n} never opened or closed");
            }
            let right = match (round, last) {
                (Button, Some(app)) if app == lent => !away && got == [true, false, false],
                (Twice, _) if person::kind_in_front() == "Shell_TrayWnd" => got == [false; 3],
                (_, app) => app == Some(theirs) && got == [false, true, false] && away == (round == Button),
            };
            if !right {
                {
                    println!("WRONG {n} {round:?} {late}");
                    wrong.push((n, round, late));
                }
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
        let right = if round == Escape { last == Some(theirs) } else { last == first };
        if n > 0 && (!listed || !stayed || !right) {
            {
                println!("WRONG {n} {round:?} {late}");
                wrong.push((n, round, late));
            }
        }
    }
    ended.store(true, SeqCst);
    println!("TOTAL {} of {count} {wrong:?}", wrong.len());
    assert!(wrong.is_empty(), "{wrong:?}");
    let _ = asked;
}
