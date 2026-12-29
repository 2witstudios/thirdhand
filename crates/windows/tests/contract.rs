//! What every platform has to do alike, on a real form. It opens windows and takes the front, so it runs
//! on machines nobody is using: `cargo test -p windows-hands -- --ignored`.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use engine::chord::Chord;
use engine::claims::{ELSEWHERE, THEIRS};
use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level, Whose};
use engine::table::Table;
use engine::view::{Role, View};
use hands::contract::{ALL, Stage};
use hands::{Action, Hands, LONGEST_CALL, Menu, MenuItem, Scope, Trouble};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;
use windows_hands::Windows;

mod person;
mod stage;
use person::{click, click_in, press, run_of, shown, switch_to};
use stage::{Form, at_full, folder, open, wait};

#[test]
#[ignore = "opens windows and takes the front"]
fn the_contract() {
    let folder = folder("contract");
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut failed = Vec::new();
    for (n, (name, test)) in ALL.iter().enumerate().filter(|(_, (name, _))| name.contains(&only)) {
        let form = open(&folder, n, "form");
        let theirs = form.front();
        let from = form.hands.now();
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| test(&form)));
        let mut result = run.unwrap_or_else(|_| Err("it panicked".to_owned()));
        if result.is_ok() && form.front() != theirs {
            let is = person::what_is_in_front();
            result = Err(format!("in front was left {is}, {:?}", form.hands.person().front));
        }
        println!("{} ms  {name}: {result:?}", form.hands.now().since(from).as_millis());
        failed.extend(result.err().map(|e| format!("{name}: {e}")));
    }
    let _ = std::fs::remove_dir_all(&folder);
    assert!(failed.is_empty(), "{failed:#?}");
}

/// `Told` is claimed for these, so each has to reach the app. Some of the rows aren't in view.
#[test]
#[ignore = "opens windows and takes the front"]
fn tabs_tables_and_lists_tell_their_app() {
    let folder = folder("lists");
    let form = open(&folder, 0, "lists");
    let (engine, call) = at_full();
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

/// Windows lays a new window on top, and a click meant for the person's own would land in it. Nor does it come up later, when
/// the agent types there.
#[test]
#[ignore = "opens windows and takes the front"]
fn an_app_opened_for_an_agent_lies_behind() {
    let folder = folder("behind");
    let form = open(&folder, 0, "form");
    let theirs = form.front();
    let (engine, call) = at_full();
    let seen = engine.look(&call, Some("Character Map"), None, None);
    let front = person::what_is_in_front();
    let app = form.hands.find("Character Map").unwrap();
    // The topmost first.
    let order = || {
        let (mut order, mut last) = (Vec::new(), None);
        // SAFETY: takes handles.
        while let Ok(next) = unsafe { FindWindowExW(None, last, None, None) } {
            // SAFETY: takes a handle.
            if unsafe { IsWindowVisible(next) }.as_bool() {
                order.extend(run_of(next));
            }
            last = Some(next);
        }
        order
    };
    let at = |order: &[u64], run: Option<u64>| order.iter().position(|r| Some(*r) == run);
    let opened = order();
    // Its first task, most often: the field gets the focus for that, and may bring the window up.
    let text = serde_json::json!([{ "do": "type", "target": "Characters to copy :", "text": "Ada" }]);
    let done = engine.act(&call, "Character Map", &text).text;
    std::thread::park_timeout(Duration::from_millis(300));
    let worked_in = order();
    let _ = Command::new("taskkill").args(["/f", "/pid", &app.run.to_string()]).output();
    // Not "confirmed": such a rich text field ends with a line end of its own, and is told as holding something else.
    assert!(done.contains("= \"Ada"), "{done}, of {}", seen.text);
    for (when, order) in [("opened", opened), ("worked in", worked_in)] {
        assert!(at(&order, Some(app.run)).is_some(), "it has no window: {}", seen.text);
        assert!(
            at(&order, theirs) < at(&order, Some(app.run)),
            "{when}, it lies on top: {theirs:?}, {app:?}, {order:?}, in front was {front}"
        );
    }
}

/// "The app doesn't answer" is told as "nothing was done". That isn't true once a menu was opened.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_menu_that_was_opened_is_no_app_that_hangs() {
    let folder = folder("hollow");
    let form = open(&folder, 0, "hollow");
    let app = form.hands.find("Contract").unwrap();
    let view = form.hands.read(&app, Scope::Whole, form.hands.now() + LONGEST_CALL).unwrap();
    let go = view.controls.iter().find(|c| c.label == "Go").unwrap().clone();
    let item = MenuItem { path: vec!["Hollow".to_owned(), "Save".to_owned()], leads: false };
    // One agent from its first step to its last, as over a connection.
    let caller = Caller { agent: Some(Whose::Connection(1)), ..Caller::at(Level::Full) };
    let table = Table::new(caller, Vec::new());
    let act = |action| {
        let now = form.hands.now();
        let case =
            Case { app: app.clone(), action, view: &view, gone: &[], marked: false, stood: false, now };
        let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
        form.hands.act(permit, form.hands.now() + LONGEST_CALL)
    };
    // A menu's command goes only to a window the agent has used something in. Another isn't even opened, and one that the
    // person has in front not to be read either: what they type would go into it.
    let early = format!("{:?}", act(Action::Menu(item.clone())));
    let theirs = form.front().unwrap();
    click_in(shown(app.run));
    // While a window comes forward, a control that speaks for itself is told as a plain pane for a moment.
    wait(&form.hands, "the form in front, with its menu", || {
        let now = form.hands.read(&app, Scope::Whole, form.hands.now() + LONGEST_CALL);
        let there = |v: View| v.controls.iter().any(|c| c.label == "Hollow" && c.role == Role::MenuItem);
        form.front() == Some(app.run) && now.is_ok_and(there)
    });
    let under = Menu::Under(&["Hollow".to_owned()]);
    let looked = format!("{:?}", form.hands.menu(&app, under, form.hands.now() + LONGEST_CALL));
    assert_eq!(form.front(), Some(app.run), "it was read from behind, which shows nothing: {looked}");
    click_in(shown(theirs));
    assert!(early.contains(ELSEWHERE) && looked.contains(THEIRS), "{early}, {looked}");
    assert!(!form.told().iter().any(|t| t == "Hollow"), "its menu was opened: {early}, {looked}");
    // What they did up to 2 s before a step counts as done after it.
    std::thread::park_timeout(engine::claims::BEFORE + Duration::from_millis(200));
    act(Action::Press(go)).unwrap();
    let said = act(Action::Menu(item));
    println!("it said {said:?}, and the form was told {:?}", form.told());
    assert!(form.told().iter().any(|t| t == "Hollow"), "its menu wasn't opened: {said:?}");
    assert!(matches!(said, Err(Trouble::Cannot(why)) if why.contains("was opened")), "{said:?}");
    // Reading one is asked again, and changes nothing.
    let read = form.hands.menu(&app, Menu::Under(&["Hollow".to_owned()]), form.hands.now() + LONGEST_CALL);
    assert!(matches!(read, Err(Trouble::Hung)), "{read:?}");
}

/// The engine offers such a key before it takes the front, and also where the app is in front by itself.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_text_key_without_a_control_needs_the_front_and_not_only_behind() {
    let folder = folder("nowhere");
    let form = open(&folder, 0, "form");
    let app = form.hands.find("Contract").unwrap();
    let (window, theirs) = (shown(app.run), shown(form.front().unwrap()));
    switch_to(window);
    wait(&form.hands, "the form in front", || form.front() == Some(app.run));
    let mut place = RECT::default();
    // SAFETY: the name outlives the call, and the rectangle lives here.
    unsafe { GetWindowRect(FindWindowExW(Some(window), None, w!("Edit"), None).unwrap(), &mut place) }
        .unwrap();
    click(((place.left + place.right) / 2, (place.top + place.bottom) / 2));
    let until = || form.hands.now() + LONGEST_CALL;
    let has_cursor = || form.hands.read(&app, Scope::Visible, until()).unwrap().focus.is_some();
    wait(&form.hands, "the cursor in a field", has_cursor);
    let (before, mut wrong) = (form.told(), Vec::new());
    for front in [window, theirs] {
        switch_to(front);
        wait(&form.hands, "the right one in front", || form.front() == run_of(front));
        for key in ["x", "backspace", "ctrl+v"] {
            let mut view = form.hands.read(&app, Scope::Visible, until()).unwrap();
            view.focus = None;
            let table = Table::new(Caller::at(Level::Full), Vec::new());
            let (action, now) = (Action::Keys(Chord::parse(key).unwrap(), None), form.hands.now());
            let case =
                Case { app: app.clone(), action, view: &view, gone: &[], marked: false, stood: false, now };
            let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else {
                panic!("no leave for {key}")
            };
            let said = form.hands.act(permit, until());
            // Or the rule for keys refuses it before that.
            if !matches!(said, Err(Trouble::NeedsFront(_) | Trouble::Cannot(_))) {
                wrong.push(format!("{key}, in front by itself {}: {said:?}", front == window));
            }
        }
    }
    std::thread::park_timeout(Duration::from_millis(300));
    assert_eq!((form.told(), wrong), (before, Vec::new()), "a key was pressed, or the answer was another");
}

/// Only prints: how long a read takes, which decides how long everything takes.
#[test]
#[ignore = "opens windows and takes the front"]
fn how_long_reading_takes() {
    let folder = folder("reads");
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
/// person's next click would land in it. And a field that gets the focus brings its window up with it.
#[test]
#[ignore = "opens windows and takes the front"]
fn what_an_app_raises_later_goes_back() {
    let folder = folder("raised");
    let (engine, call) = at_full();
    let click = serde_json::json!([{ "do": "click", "target": "Before" }]);
    let text = serde_json::json!([{ "do": "type", "target": "Name", "text": "Ada" }]);
    for (n, (over_before, step)) in [(true, &click), (false, &click), (false, &text)].into_iter().enumerate()
    {
        let form = open(&folder, n, "form");
        let theirs = shown(form.front().unwrap());
        let other = shown(form.hands.find("Contract").unwrap().run);
        // The app does it itself: what this process does, where the hands are too, isn't announced to them.
        // SAFETY: a handle and numbers. The app has done it once this is back.
        let raise = || unsafe { SendMessageW(other, WM_APP + 1, None, None) };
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
            let done = engine.act(&call, "Contract", step);
            assert!(stays(500), "it lay there before: {}", done.text);
            continue;
        }
        let done = engine.act(&call, "Contract", step);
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
    let folder = folder("late");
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
        // A person sees what came before they press again. In the very moment the front changes, Windows may leave the
        // list standing for 10 s, without thirdhand too.
        let seen = now() + Duration::from_millis(500);
        while now() < seen {
            std::thread::yield_now();
        }
        press(VK_MENU, false);
        press(VK_TAB, false);
        press(VK_TAB, true);
        let from = now();
        press(VK_MENU, true);
        wait(&form.hands, "Alt+Tab to begin", person::choosing);
        // The list itself may still be there. It is no app, and the record passes over it.
        wait(&form.hands, "Alt+Tab", || person::chosen().is_some());
        let took = now().since(from);
        wait(&form.hands, "Alt+Tab in the record", || person::chosen().is_some_and(says));
        took
    };
    let took = (0..10).map(tab).collect();
    told("Alt+Tab, from letting go until it is in front", took);
}

/// How much of the machine was at work between two of these, in percent.
fn busy(from: [u64; 2], to: [u64; 2]) -> u64 {
    let (idle, all) = (to[0] - from[0], to[1] - from[1]);
    if all == 0 { 0 } else { 100 - 100 * idle.min(all) / all }
}

/// What the machine's processors have idled, and all their time.
fn worked() -> [u64; 2] {
    use windows::Win32::Foundation::FILETIME;
    let mut t = [FILETIME::default(); 3];
    let [idle, kernel, user] = &mut t;
    // SAFETY: writes the three it is given.
    unsafe { windows::Win32::System::Threading::GetSystemTimes(Some(idle), Some(kernel), Some(user)) }.unwrap();
    let of = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // The kernel's has the idle time in it.
    [of(t[0]), of(t[1]) + of(t[2])]
}

fn summed(what: &str, mut all: Vec<(u128, u64)>) {
    all.sort_unstable();
    let ms = |of: usize| all[all.len() * of / 100].0;
    let over = |least: u128| all.iter().filter(|a| a.0 >= least).count();
    println!(
        "ALL {what}: {}; median {} ms, 95 of 100 in {}; from 500 ms {}, from 1000 ms {}; longest (ms, busy %) {:?}",
        all.len(), ms(50), ms(95), over(500), over(1000), &all[all.len() - 5..]
    );
}

/// Measuring: the first reads of an app that has just come, and what there is when one says that it hangs.
#[test]
#[ignore = "opens windows and takes the front"]
fn first_reads() {
    let folder = folder("first");
    let (mut first, mut later) = ([Vec::new(), Vec::new()], Vec::new());
    let mut hung = [0, 0];
    let began = std::time::Instant::now();
    for n in 0..200 {
        if began.elapsed() > Duration::from_secs(420) {
            break;
        }
        let shows = ["form", "lists"][n % 2];
        let before = worked();
        let form = open(&folder, n, shows);
        let app = form.hands.find("Contract").unwrap();
        let own = app.run == u64::from(form.apps[0].id());
        let opening = busy(before, worked());
        let _ = form.hands.events(&app, form.hands.now() + Duration::from_millis(40));
        for nth in 0..3 {
            let (at, from) = (worked(), form.hands.now());
            let said = form.hands.read(&app, Scope::Whole, from + LONGEST_CALL);
            let ms = form.hands.now().since(from).as_millis();
            let load = busy(at, worked());
            if nth == 0 { first[n % 2].push((ms, load)) } else { later.push((ms, load)) }
            if let Err(why) = said {
                hung[usize::from(nth > 0)] += 1;
                let from = form.hands.now();
                let answers = person::answers(shown(app.run));
                let after = form.hands.now().since(from).as_millis();
                println!("NO ANSWER, round {n} {shows}, read {nth}: {why:?} after {ms} ms, machine {load} % busy, {opening} % while it opened; its own process: {own}; right after, a message is answered: {answers}, in {after} ms");
            }
        }
    }
    let [form, lists] = first;
    summed("first reads, form", form);
    summed("first reads, lists", lists);
    summed("later reads", later);
    println!("ALL reads without an answer: {} first, {} later", hung[0], hung[1]);
}

/// Measuring: clicks that are said to be without an answer, in an app that did hear them.
#[test]
#[ignore = "opens windows and takes the front"]
fn clicks_answered() {
    let folder = folder("clicks");
    let mut all = Vec::new();
    let mut late = 0;
    let began = std::time::Instant::now();
    for n in 0..40 {
        let form = open(&folder, n, "lists");
        let (engine, call) = at_full();
        for (label, told) in [("Two", "Tab=1"), ("Row 45", "Row=45"), ("Line 1", "Line=1"), ("Line 50", "Line=50"), ("Row 3", "Row=3"), ("Line 2", "Line=2")] {
            if began.elapsed() > Duration::from_secs(480) {
                break;
            }
            let steps = serde_json::json!([{ "do": "click", "target": label }]);
            let (at, from) = (worked(), form.hands.now());
            let done = engine.act(&call, "Contract", &steps).text;
            let ms = form.hands.now().since(from).as_millis();
            let load = busy(at, worked());
            all.push((ms, load));
            if !done.contains("confirmed:") {
                late += 1;
                let heard = form.told();
                let line = done.lines().nth(1).unwrap_or_default();
                println!("NOT CONFIRMED, round {n}, {label}, {ms} ms, machine {load} % busy, the app heard it: {}: {line}", heard.last().map(String::as_str) == Some(told));
            }
        }
    }
    summed("clicks", all);
    println!("ALL clicks not confirmed: {late}");
}
