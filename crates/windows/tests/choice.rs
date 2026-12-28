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
    /// The same with the clock.
    Clock,
    /// They go from one window to the other of their own app with Alt+Tab.
    Own,
    /// Win+F13, which opens nothing, in every second round. How long the front takes to go back.
    Nothing,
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
    let count: usize = std::env::var("ROUNDS").unwrap().parse().unwrap();
    let kind = match std::env::var("CHOICE").unwrap().as_str() {
        "GivenBack" => GivenBack,
        "Start" => Start,
        "Quick" => Quick,
        "Twice" => Twice,
        "Clock" => Clock,
        "Own" => Own,
        "Nothing" => Nothing,
        "Taskbar" => Taskbar,
        "Escape" => Escape,
        "Itself" => return by_itself(&form, count),
        _ => Button,
    };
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
    // On a new machine the quick settings can come back by themselves 0.3 s after they were closed for the first time.
    // So they were open once before, with nothing lent.
    if kind == Quick {
        switch_to(shown(theirs));
        pass(500);
        let network = person::on_the_taskbar("Network");
        for open in [true, false] {
            person::click(network);
            wait(&form.hands, "the quick settings", || {
                (person::kind_in_front() == "ControlCenterWindow") == open
            });
            pass(1000);
        }
        if person::kind_in_front() == "ControlCenterWindow" {
            println!("the quick settings came back by themselves");
            tap(VK_ESCAPE);
        }
    }
    let (mut wrong, mut asked) = (Vec::new(), 0);
    for (n, round) in rounds.into_iter().enumerate() {
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            pass(20);
            // After the quick settings of Server 2025, Windows can leave nothing in front, and then only a click helps.
            if person::in_front().is_none() {
                eprintln!("nothing is in front, so they click");
                person::click_in(shown(theirs));
                pass(100);
            }
            form.front() == Some(theirs)
        });
        if round == Own {
            // Their two windows lie one behind the other, whichever they were in last.
            let two = person::both_shown(theirs);
            assert!(two.len() == 2, "their second window isn't there");
            switch_to(two[1]);
            pass(100);
            switch_to(two[0]);
        }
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
            Clock => person::on_the_taskbar("Clock"),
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
            if round == Nothing {
                if n % 4 < 2 {
                    press(VK_LWIN, false);
                    tap(VK_F13);
                    press(VK_LWIN, true);
                }
                return;
            }
            if [Twice, Button, Quick, Clock].contains(&round) {
                person::click(spot);
                if round == Clock {
                    let end = form.hands.now() + Duration::from_secs(8);
                    while person::kind_in_front() != MENU && form.hands.now() < end {
                        std::thread::yield_now();
                    }
                    pass(700);
                    eprintln!("the clock brought {}", person::kind_in_front());
                    person::click(spot);
                } else if round != Button {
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
            for _ in 0..if round == Own { 1 + n % 2 } else { 2 + n % 2 } {
                tap(VK_TAB);
            }
        };
        let (mut stayed, mut said) = (true, String::new());
        let from = form.hands.now();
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
        if round == Nothing {
            let step = form.hands.now().since(from);
            let end = form.hands.now() + Duration::from_secs(2);
            while form.front() != Some(theirs) && form.hands.now() < end {
                std::thread::yield_now();
            }
            let back = form.hands.now().since(from) - step;
            let next = form.hands.now();
            let again = engine.act(&call, "Contract", &json!([{ "do": "front" }])).text;
            println!(
                "BACK {n} pressed {} late {late} step {step:?} back {back:?} next {:?} {}",
                n % 4 < 2,
                form.hands.now().since(next),
                again.replace('\n', " ")
            );
            pass(800);
            if form.front() != Some(theirs) {
                println!("WRONG {n} {round:?} {late}");
                wrong.push((n, round, late));
            }
            continue;
        }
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
        if [Twice, Button, Quick, Clock].contains(&round) {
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
                (Twice | Clock | Quick, _) if person::kind_in_front() == "Shell_TrayWnd" => got == [false; 3],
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
        pass(60);
        press(VK_MENU, true);
        wait(&form.hands, "what they chose", || chosen().is_some());
        let first = chosen();
        let window = person::window_in_front();
        pass(700);
        let last = form.front();
        let same = person::window_in_front() == window;
        println!(
            "{n} {round:?}: the list was up {listed}, stayed and no key went out {stayed}, {first:?} came, then \
             {last:?}; {theirs} is theirs, {lent} was lent. {said}"
        );
        let right = if round == Escape { last == Some(theirs) } else { last == first && same };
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

/// The letters among the keys. The Windows key itself goes to the app in front, too, with thirdhand and without.
fn letters(books: &[String; 3]) -> [usize; 3] {
    let letter = |l: &&str| ["key 81", "key 90", "key 113", "key 122"].contains(l);
    books.each_ref().map(|b| b.lines().filter(letter).count())
}

/// The agent's app was lent the front a while ago, a step is done in it from behind, they open something and leave it,
/// and then that app comes by itself.
fn by_itself(form: &stage::Form, count: usize) {
    let (theirs, lent) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let pass = |ms| {
        let end = form.hands.now() + Duration::from_millis(ms);
        while form.hands.now() < end {
            std::thread::yield_now();
        }
    };
    let whats = [
        "nothing",
        "clock",
        "quick settings",
        "empty taskbar",
        "start, Escape",
        "start, twice",
        "Alt+Tab, Escape",
        "its button",
    ];
    for n in 0..count.min(64) {
        let what = whats[n % whats.len()];
        let late = if n / whats.len() % 2 == 0 { 100 } else { 1300 };
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            form.front() == Some(theirs)
        });
        pass(500);
        let _ = engine.act(&call, "Contract", &json!([{ "do": "front" }]));
        pass(1200);
        let _ = engine.act(&call, "Contract", &json!([{ "do": "click", "target": "News" }]));
        let twice = |name: &str| {
            let spot = person::on_the_taskbar(name);
            person::click(spot);
            pass(700);
            person::click(spot);
        };
        match what {
            "clock" => twice("Clock"),
            "quick settings" => twice("Network"),
            "start, twice" => twice("Start"),
            "empty taskbar" => person::click_beside_the_apps(),
            "start, Escape" => {
                tap(VK_LWIN);
                pass(700);
                tap(VK_ESCAPE);
            }
            "Alt+Tab, Escape" => {
                press(VK_MENU, false);
                tap(VK_TAB);
                pass(300);
                tap(VK_ESCAPE);
                press(VK_MENU, true);
            }
            "its button" => person::click_on_the_taskbar("Contract"),
            _ => {}
        }
        pass(late);
        let before = person::kind_in_front();
        if what != "its button" {
            switch_to(shown(lent));
        }
        let mut came = false;
        let end = form.hands.now() + Duration::from_millis(1000);
        while form.hands.now() < end {
            came |= form.front() == Some(lent);
            std::thread::yield_now();
        }
        let last = form.front();
        let who = if last == Some(lent) {
            "the agent's"
        } else if last == Some(theirs) {
            "theirs"
        } else {
            "Windows'"
        };
        println!("ITSELF {what}, {late} ms: over {before}, came {came}, in the end {who}");
        person::put_back(shown(lent));
        if person::kind_in_front() == MENU {
            tap(VK_ESCAPE);
        }
    }
}
