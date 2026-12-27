//! What every platform has to do alike, on a real form. It opens windows and takes the front, so it runs
//! on machines nobody is using: `cargo test -p windows-hands -- --ignored`.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::{Call, Engine, Limits};
use hands::contract::{ALL, Stage};
use hands::{Hands, LONGEST_CALL, Moment, Scope};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_hands::Windows;

mod person;
use person::{click_in, in_front, press, run_of, shown, switch_to};

struct Form {
    hands: Windows,
    book: PathBuf,
    apps: Vec<Child>,
}

impl Stage for Form {
    fn hands(&self) -> &dyn Hands {
        &self.hands
    }
    fn told(&self) -> Vec<String> {
        std::fs::read_to_string(&self.book).unwrap_or_default().lines().map(str::to_owned).collect()
    }
    fn front(&self) -> Option<u64> {
        in_front()
    }
}

impl Drop for Form {
    fn drop(&mut self) {
        for app in &mut self.apps {
            let _ = app.kill().and_then(|()| app.wait());
        }
    }
}

fn wait(hands: &Windows, what: &str, done: impl Fn() -> bool) {
    let end: Moment = hands.now() + Duration::from_secs(10);
    while !done() {
        let (kind, person) = (person::kind_in_front(), hands.person());
        assert!(hands.now() < end, "{what}: a {kind} in front, {person:?}, apps {:?}", hands.apps());
        std::thread::yield_now();
    }
}

fn open(folder: &Path, n: usize, shows: &str) -> Form {
    let book = folder.join(format!("{n}.txt"));
    let copy = |name: &str| {
        let to = folder.join(name);
        if !to.exists() {
            std::fs::copy(env!("CARGO_BIN_EXE_contract-form"), &to).unwrap();
        }
        to
    };
    let mut form = Form { hands: Windows::new(), book, apps: Vec::new() };
    form.apps.push(Command::new(copy("Contract.exe")).arg(&form.book).arg(shows).spawn().unwrap());
    wait(&form.hands, "the form", || form.hands.find("Contract").is_some_and(|a| a.running));
    let theirs =
        Command::new(copy("Someone.exe")).arg(folder.join("someone.txt")).arg("front").spawn().unwrap();
    let pid = u64::from(theirs.id());
    form.apps.push(theirs);
    wait(&form.hands, "the app in front", || form.hands.person().front.app == Some(pid));
    form
}

#[test]
#[ignore = "opens windows and takes the front"]
fn the_contract() {
    let folder = std::env::temp_dir().join(format!("thirdhand-contract-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut failed = Vec::new();
    for (n, (name, test)) in ALL.iter().enumerate().filter(|(_, (name, _))| name.contains(&only)) {
        let form = open(&folder, n, "form");
        let theirs = form.front();
        let from = form.hands.now();
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| test(&form)));
        let mut result = run.unwrap_or_else(|_| Err("it panicked".to_owned()));
        if result.is_ok() && form.front() != theirs {
            result = Err("the form was left in front".to_owned());
        }
        println!("{} ms  {name}: {result:?}", form.hands.now().since(from).as_millis());
        failed.extend(result.err().map(|e| format!("{name}: {e}")));
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert!(failed.is_empty(), "{failed:#?}");
}

struct Nobody;
impl Ask for Nobody {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        Said::Nobody
    }
}

/// `Told` is claimed for these, so each has to reach the app. Some of the rows aren't in view.
#[test]
#[ignore = "opens windows and takes the front"]
fn tabs_tables_and_lists_tell_their_app() {
    let folder = std::env::temp_dir().join(format!("thirdhand-lists-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let form = open(&folder, 0, "lists");
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let caller = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller, person: &Nobody, cancelled: &|| false };
    let mut wrong = Vec::new();
    let all = [
        ("Two", "Tab=1"),
        ("Row 45", "Row=45"),
        ("Line 1", "Line=1"),
        ("Line 50", "Line=50"),
        ("Row 3", "Row=3"),
        ("Line 2", "Line=2"),
    ];
    for (label, told) in all {
        let steps = serde_json::json!([{ "do": "click", "target": label }]);
        let done = engine.act(&call, "Contract", &steps);
        let (heard, first) = (form.told(), done.text.lines().nth(1).unwrap_or_default().to_owned());
        println!("{first} It was told {heard:?}.");
        if heard.last().map(String::as_str) != Some(told) || !first.contains("confirmed:") {
            wrong.push(format!("{label}: {heard:?}\n{}", done.text));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Windows lays a new window on top, and a click meant for the person's own would land in it.
#[test]
#[ignore = "opens windows and takes the front"]
fn an_app_opened_for_an_agent_lies_behind() {
    let folder = std::env::temp_dir().join(format!("thirdhand-behind-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let form = open(&folder, 0, "form");
    let theirs = form.front();
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let caller = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller, person: &Nobody, cancelled: &|| false };
    let seen = engine.look(&call, Some("Character Map"), None, None);
    let app = form.hands.find("Character Map").unwrap();
    // The topmost first.
    let (mut order, mut last) = (Vec::new(), None);
    // SAFETY: takes handles.
    while let Ok(next) = unsafe { FindWindowExW(None, last, None, None) } {
        // SAFETY: takes a handle.
        if unsafe { IsWindowVisible(next) }.as_bool() {
            order.extend(run_of(next));
        }
        last = Some(next);
    }
    let _ = Command::new("taskkill").args(["/f", "/pid", &app.run.to_string()]).output();
    let at = |run: Option<u64>| order.iter().position(|r| Some(*r) == run);
    assert!(at(Some(app.run)).is_some(), "it has no window: {}", seen.text);
    assert!(at(theirs) < at(Some(app.run)), "it lies on top: {theirs:?}, {app:?}, {order:?}");
}

/// Only prints: how long a read takes, which decides how long everything takes.
#[test]
#[ignore = "opens windows and takes the front"]
fn how_long_reading_takes() {
    let folder = std::env::temp_dir().join(format!("thirdhand-reads-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (n, shows) in ["form", "lists"].into_iter().enumerate() {
        let form = open(&folder, n, shows);
        let app = form.hands.find("Contract").unwrap();
        for scope in [Scope::Whole, Scope::Visible] {
            let mut took: Vec<Duration> = (0..15)
                .map(|_| {
                    // Not one that was just made.
                    let _ = form.hands.events(&app, form.hands.now() + Duration::from_millis(40));
                    let from = form.hands.now();
                    form.hands.read(&app, scope, from + LONGEST_CALL).unwrap();
                    form.hands.now().since(from)
                })
                .collect();
            took.sort_unstable();
            println!("reading the {shows}, {scope:?}: median {:?}, longest {:?}", took[7], took[14]);
        }
    }
}

/// An app may raise a window again long after it has shown it, mostly on a busy computer. There the
/// person's next click would land in it.
#[test]
#[ignore = "opens windows and takes the front"]
fn what_an_app_raises_later_goes_back() {
    let folder = std::env::temp_dir().join(format!("thirdhand-raised-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let engine = Engine::new(Arc::new(Windows::new()), Limits::default());
    let caller = engine::rules::Caller::at(engine::rules::Level::Full);
    let call = Call { caller, person: &Nobody, cancelled: &|| false };
    let click = serde_json::json!([{ "do": "click", "target": "Before" }]);
    for (n, over_before) in [true, false].into_iter().enumerate() {
        let form = open(&folder, n, "form");
        let theirs = shown(form.front().unwrap());
        let other = shown(form.hands.find("Contract").unwrap().run);
        let raise = || {
            let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            // SAFETY: a handle and numbers.
            unsafe { SetWindowPos(other, Some(HWND_TOP), 0, 0, 0, 0, how) }.unwrap();
        };
        let over = || {
            // SAFETY: takes a handle.
            let above = |h: &HWND| unsafe { GetWindow(*h, GW_HWNDPREV) }.ok();
            std::iter::successors(Some(theirs), above).any(|h| h == other)
        };
        // For as long as this it has to stay so.
        let stays = |ms| {
            let end = form.hands.now() + Duration::from_millis(ms);
            while form.hands.now() < end && over() {
                std::thread::yield_now();
            }
            over()
        };
        // It is said to be in front a moment before it is on top.
        wait(&form.hands, "their window on top", || !over());
        if over_before {
            // Raised before anything was done in it: that is how the person has it.
            raise();
            assert!(stays(300), "nobody works in it, and it was put back");
            let done = engine.act(&call, "Contract", &click);
            assert!(stays(500), "it lay there before: {}", done.text);
            continue;
        }
        let done = engine.act(&call, "Contract", &click);
        assert!(!over(), "{}", done.text);
        let took = (0..20)
            .map(|_| {
                let from = form.hands.now();
                raise();
                wait(&form.hands, "its way back", || !over());
                form.hands.now().since(from)
            })
            .collect::<Vec<_>>();
        let longest = took.iter().max().copied().unwrap();
        told("raised by its app, until it is behind the person's window again", took);
        assert!(longest < Duration::from_millis(100) && form.front() == run_of(theirs));
        // A click of theirs in their own window doesn't change that.
        click_in(theirs);
        raise();
        wait(&form.hands, "its way back after a click elsewhere", || !over());
        // But when they go to the app themselves, it is let go at once.
        press(VK_MENU, false);
        press(VK_MENU, true);
        switch_to(other);
        wait(&form.hands, "the app they went to", || form.front() == run_of(other) && over());
        assert!(stays(700), "they went to it, and it was put back");
    }
}

fn told(what: &str, mut all: Vec<Duration>) {
    all.sort_unstable();
    let at = |part: usize| all[(all.len() * part / 100).min(all.len() - 1)].as_secs_f64() * 1000.0;
    println!("{what}: median {:.1} ms, 95 of 100 in {:.1}, longest {:.1}", at(50), at(95), at(100));
}

/// Only prints: how late the system reports who is in front. The limits of the engine's record go by it.
#[test]
#[ignore = "opens windows and takes the front"]
fn how_late_the_front_is_reported() {
    let folder = std::env::temp_dir().join(format!("thirdhand-late-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let form = open(&folder, 0, "form");
    let theirs = shown(form.front().unwrap());
    let other = shown(form.hands.find("Contract").unwrap().run);
    let (now, says) = (|| form.hands.now(), |run| form.hands.person().front.app == Some(run));
    // From when it was asked for until it is so, and from then until the record has it.
    let change = |begin: &dyn Fn(), run: u64| {
        let from = now();
        begin();
        wait(&form.hands, "the change", || form.front() == Some(run));
        let is = now();
        wait(&form.hands, "its report", || says(run));
        (is.since(from), now().since(is))
    };
    let pair = [(other, run_of(other).unwrap()), (theirs, run_of(theirs).unwrap())];
    let rounds = |n: usize| {
        (0..n)
            .map(|i| pair[i % 2])
            .map(|(w, run)| change(&|| switch_to(w), run))
            .unzip::<_, _, Vec<_>, Vec<_>>()
    };
    let (took, late) = rounds(100);
    told("asked for, until it is in front", took);
    told("in front, until it is reported", late);
    let busy = std::sync::atomic::AtomicBool::new(true);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() * 2 {
            s.spawn(|| {
                while busy.load(std::sync::atomic::Ordering::Relaxed) {
                    std::hint::spin_loop()
                }
            });
        }
        let (took, late) = rounds(100);
        busy.store(false, std::sync::atomic::Ordering::Relaxed);
        told("on a busy machine, asked for, until it is in front", took);
        told("on a busy machine, in front, until it is reported", late);
    });
    let mut opened = Vec::new();
    let mut more = Form { hands: Windows::new(), book: PathBuf::new(), apps: Vec::new() };
    for n in 0..5 {
        let from = now();
        let mut new = Command::new(folder.join("Someone.exe"));
        let new = new.arg(folder.join(format!("new{n}.txt"))).arg("front").spawn().unwrap();
        let run = u64::from(new.id());
        more.apps.push(new);
        wait(&form.hands, "the new app", || form.front() == Some(run));
        opened.push(form.hands.now().since(from));
    }
    told("an app that is opened, until it is in front", opened);
    drop(more);
    for (window, _) in pair {
        // Asked again: just after an app has come forward, Windows sometimes refuses.
        wait(&form.hands, "the change", || {
            switch_to(window);
            form.front() == run_of(window)
        });
    }
    // It has an order of its own, so any app will do: pressed right after a switch, it can choose the same.
    let tab = |_| {
        press(VK_MENU, false);
        press(VK_TAB, false);
        press(VK_TAB, true);
        let from = now();
        press(VK_MENU, true);
        wait(&form.hands, "Alt+Tab to begin", person::choosing);
        wait(&form.hands, "Alt+Tab", || form.front().is_some());
        let took = now().since(from);
        wait(&form.hands, "Alt+Tab in the record", || form.front().is_some_and(says));
        took
    };
    let took = (0..10).map(tab).collect();
    told("Alt+Tab, from letting go until it is in front", took);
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
    let pass = |ms| {
        let end = form.hands.now() + Duration::from_millis(ms);
        while form.hands.now() < end {
            std::thread::yield_now();
        }
    };
    let steps = serde_json::json!([{ "do": "front" }, { "do": "wait", "target": "Never", "seconds": 1 }]);
    for _ in 0..5 {
        wait(&form.hands, "their app", || {
            switch_to(shown(theirs));
            form.front() == Some(theirs)
        });
        pass(1000);
        std::thread::scope(|s| {
            let chosen = s.spawn(|| {
                wait(&form.hands, "the app it is lent to", || form.front() == Some(lent));
                let order = person::in_order();
                press(VK_MENU, false);
                for _ in 0..2 {
                    press(VK_TAB, false);
                    press(VK_TAB, true);
                }
                order
            });
            let said = engine.act(&call, "Contract", &steps).text;
            let held = person::kind_in_front();
            // Tab twice, from the first. A console that opens by itself here can lie in between.
            let order = chosen.join().unwrap();
            pass(200);
            press(VK_MENU, true);
            wait(&form.hands, "what they chose", || form.front().is_some());
            let first = form.front();
            pass(500);
            let (now, chosen) = (form.front(), order.get(2).copied());
            assert!(now == chosen, "{now:?}, {first:?} first, {held}, {theirs}, {lent}, {order:?}: {said}");
        });
    }
}
