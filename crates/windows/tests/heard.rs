//! A click of the person's that we haven't heard of yet is waited for, and nothing else is.
//! `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
//!
//! Six faults that must turn it red, on Server 2025 and on ARM:
//! - `choice::click_awaited` says no each time.
//! - It asks whether the pointer is over the very window that came, and not whether it is over that app.
//! - What it waited for is noted as if it had come only then.
//! - It doesn't ask whether the app would be sent back at all.
//! - `ears::unheard` says yes each time.
//! - `ears::hands` notes a key as it does a move.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::{CloseHandle, HWND, WPARAM};
use windows::Win32::System::Threading::{OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_X;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageW, WM_APP};
use windows::core::{HSTRING, w};
use windows_hands::Windows;

mod person;
mod stage;
use person::{click_in, in_front, shown, switch_to};
use stage::{Form, at_full, folder, open, wait};

/// A wait for a click takes 70 ms if nothing is heard, and 35 if it can have come in the same step of the clock as the last that
/// was heard.
const NO_WAIT: Duration = Duration::from_millis(10);
const ONE_WAIT: Duration = Duration::from_millis(130);

fn named(title: &str) -> HWND {
    // SAFETY: the names outlive the call.
    unsafe { FindWindowW(w!("ContractForm"), &HSTRING::from(title)) }.unwrap()
}

fn pass(form: &Form, ms: u64) {
    let end = form.hands.now() + Duration::from_millis(ms);
    while form.hands.now() < end {
        std::thread::yield_now();
    }
}

/// How long it takes until then.
fn until(form: &Form, what: &str, done: impl Fn() -> bool) -> Duration {
    let since = form.hands.now();
    wait(&form.hands, what, done);
    form.hands.now().since(since)
}

fn median(mut all: Vec<Duration>) -> Duration {
    all.sort();
    println!("{all:?}");
    all[all.len() / 2]
}

/// The next click brings the app forward only 100 ms later.
fn slow_once(form: HWND) {
    // SAFETY: a message without content.
    unsafe { SendMessageW(form, WM_APP, None, None) };
}

/// Nothing is heard of the person until this is done. What they do meanwhile is heard after it.
fn unheard(hands: &Windows, does: impl FnOnce()) {
    // SAFETY: a thread of this program, and it goes on whatever happens in between.
    unsafe {
        let ears = OpenThread(THREAD_SUSPEND_RESUME, false, person::ears()).unwrap();
        // It can be holding what others need just then. So they are asked first, and it goes on once more if they get no answer.
        while !std::thread::scope(|s| {
            assert!(SuspendThread(ears) != u32::MAX, "it can't be held");
            let asks = s.spawn(|| hands.person());
            let end = hands.now() + Duration::from_millis(200);
            while !asks.is_finished() && hands.now() < end {
                std::thread::yield_now();
            }
            asks.is_finished() || ResumeThread(ears) == u32::MAX
        }) {}
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(does));
        assert!(ResumeThread(ears) != u32::MAX, "it can't go on");
        CloseHandle(ears).unwrap();
        done.unwrap();
    }
}

/// They click in the app that a step works in from behind. It is in front, and looked at, before we hear of the click. The click
/// can be over by then, and the move by nothing that we send can come just before it or just after.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_click_that_isnt_heard_yet_counts() {
    let folder = folder("unheard");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let mut wrong = Vec::new();
    for round in 0..12 {
        let how = ["quick", "held", "after a move of ours", "before a move of ours"][round % 4];
        switch_to(shown(theirs));
        wait(&form.hands, "their app", || form.hands.person().front.theirs == Some(theirs));
        pass(&form, 1300);
        engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
        pass(&form, 100);
        let mut waited = false;
        unheard(&form.hands, || {
            if how == "after a move of ours" {
                person::move_by_nothing();
            }
            if how == "held" {
                person::hold_over(shown(other), shown(other));
            } else {
                click_in(shown(other));
            }
            if how == "before a move of ours" {
                person::move_by_nothing();
            }
            wait(&form.hands, "the app they clicked in", || in_front() == Some(other));
            waited = form.hands.person().front.theirs != Some(other);
            pass(&form, 20);
        });
        pass(&form, 500);
        let (is, front) = (in_front(), form.hands.person().front);
        if how == "held" {
            person::drop_it();
        }
        println!(
            "{round}, {how}: not heard yet {waited}, in front {is:?}, {other} is what they clicked, {front:?}"
        );
        assert!(waited, "it was heard, so this shows nothing");
        if is != Some(other) || front.theirs != Some(other) {
            wrong.push((round, how));
        }
    }
    assert!(wrong.is_empty(), "sent back: {wrong:?}");
}

/// The agent's window is the active one of an app behind. They click into their own window of that app, and for a moment the
/// agent's is in front, as a question is that has just come up (run 52425611186).
#[test]
#[ignore = "opens windows and takes the front"]
fn a_click_into_another_window_of_that_app_counts_too() {
    let folder = folder("another");
    let form = open(&folder, 0, "two");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (agents, own) = (named("Contract"), named("Theirs"));
    let (engine, call) = at_full();
    let (mut seen, mut nothing, mut wrong) = (0, 0, Vec::new());
    for round in 0..24 {
        if seen == 12 {
            break;
        }
        let how = ["heard late", "heard at once", "in another app"][seen % 3];
        switch_to(shown(theirs));
        wait(&form.hands, "their app", || form.hands.person().front.theirs == Some(theirs));
        pass(&form, 1300);
        engine.act(&call, "Contract", &serde_json::json!([{ "do": "type", "target": "Name", "text": "a" }]));
        // SAFETY: a window of the test's form, and the messages carry a number at most.
        unsafe {
            SendMessageW(agents, WM_APP + 1, Some(WPARAM(1)), None);
            SendMessageW(agents, WM_APP + 2, None, None);
        }
        pass(&form, 100);
        let mut first = String::new();
        let mut clicks = || {
            if how == "in another app" {
                click_in(shown(theirs));
                switch_to(agents);
            } else {
                click_in(own);
            }
            wait(&form.hands, "that app", || in_front() == Some(other));
            first = person::title_in_front();
            // Whoever looks now hears that it came.
            form.hands.person();
            pass(&form, 60);
        };
        if how == "heard at once" {
            clicks()
        } else {
            unheard(&form.hands, clicks)
        }
        pass(&form, 500);
        let (is, title) = (in_front(), person::title_in_front());
        println!("{round}, {how}: first {first}, then {title:?} of {is:?}, {:?}", form.hands.person().front);
        let right = if how == "in another app" { is == Some(theirs) } else { title == "Theirs" };
        if !right {
            wrong.push((round, how));
        }
        // It is there for 30 ms, and a busy machine may not look in time. Then a round that ends right shows nothing.
        if first == "Contract" {
            seen += 1;
        } else {
            nothing += 1;
        }
    }
    println!("{nothing} rounds showed nothing: the agent's window wasn't seen first");
    assert!(wrong.is_empty(), "the front went to the wrong one: {wrong:?}");
    assert_eq!(seen, 12, "the agent's window hardly ever came first");
}

/// For 5 s after a step an app's coming is our doing (`quirks::LATE`). It comes by itself just before they are over, with their
/// pointer moving over it, and the wait for a click ends only after them. It came in time, so it goes back.
#[test]
#[ignore = "opens windows and takes the front"]
fn an_app_that_came_in_time_goes_back_though_the_wait_ends_later() {
    let folder = folder("in-time");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let (mut told, mut wrong) = (0, Vec::new());
    for round in 0..12 {
        if told == 3 {
            break;
        }
        switch_to(shown(theirs));
        wait(&form.hands, "their app", || form.hands.person().front.theirs == Some(theirs));
        let before = form.told().len();
        // The 5 s begin just before the app hears of the click.
        let clicked = std::thread::scope(|s| {
            let clicked = s.spawn(|| {
                wait(&form.hands, "the click", || form.told().len() > before);
                form.hands.now()
            });
            engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
            clicked.join().unwrap()
        });
        let over = clicked + Duration::from_secs(5);
        let mut came = clicked;
        pass(&form, 4000);
        person::point_at(shown(other));
        unheard(&form.hands, || {
            person::moving(|| {
                while form.hands.now() + Duration::from_millis(50) < over {
                    std::thread::yield_now();
                }
                switch_to(shown(other));
                wait(&form.hands, "the app", || in_front() == Some(other));
                came = form.hands.now();
                form.hands.person();
                pass(&form, 150);
            });
        });
        pass(&form, 500);
        let (left, is, front) = (over.since(came), in_front(), form.hands.person().front);
        println!(
            "{round}: it came {left:?} before the 5 s were over, in front {is:?}, theirs {theirs}, {front:?}"
        );
        // Sooner than that the wait can end in time, and later it can be too late for the app.
        if left < Duration::from_millis(20) || left > Duration::from_millis(55) {
            continue;
        }
        told += 1;
        if is != Some(theirs) || front.theirs != Some(theirs) {
            wrong.push(round);
        }
    }
    assert_eq!(told, 3, "it never came at the right time, so this shows nothing");
    assert!(wrong.is_empty(), "it came in time and stayed: {wrong:?}");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn only_a_click_that_isnt_heard_yet_is_waited_for() {
    let folder = folder("heard");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let scene = || {
        switch_to(shown(theirs));
        wait(&form.hands, "their app", || form.hands.person().front.theirs == Some(theirs));
        engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
    };

    // They press the button in an app that is slow, and we hear of it before it comes forward. It is theirs at once.
    let slow = (0..7).map(|_| {
        scene();
        // The click that the last round ended with is over.
        pass(&form, 1100);
        slow_once(shown(other));
        person::hold_over(shown(other), shown(other));
        // Letting go isn't a click, and we don't note it.
        pass(&form, 50);
        person::drop_it();
        assert_eq!(in_front(), Some(theirs), "it came forward too soon");
        // The mouse moves until then, as our own does after a step. That can hide no click that was heard before it.
        person::moving(|| wait(&form.hands, "the app they clicked in", || in_front() == Some(other)));
        until(&form, "the record", || form.hands.person().front.theirs == Some(other))
    });
    let slow = median(slow.collect());

    // They clicked a while ago, and their pointer lies over the app as it comes by itself. That is noted at once, and it goes back.
    // What is measured ends with the note: how long a window takes to change places depends on the machine.
    let comes = || {
        let since = form.hands.person().front.since;
        switch_to(shown(other));
        let noted = until(&form, "that it came", || form.hands.person().front.since != since);
        wait(&form.hands, "their app again", || in_front() == Some(theirs));
        noted
    };
    // They type a letter, in turns 100 ms before it and just before it. It is heard, and calls no app, so it holds up nothing.
    // Noted after 0.2 to 0.5 ms, and after 33 to 39 where a key was taken for a move (run 52431696274).
    let (mut old, mut letters) = (Vec::new(), Vec::new());
    for round in 0..14 {
        scene();
        click_in(shown(theirs));
        pass(&form, 1300);
        person::point_at(shown(other));
        let just_now = round % 2 == 1;
        if !just_now {
            person::tap(VK_X);
        }
        pass(&form, 100);
        if just_now {
            person::tap(VK_X);
        }
        (if just_now { &mut letters } else { &mut old }).push(comes());
    }
    let (old, letters) = (median(old), median(letters));

    // They only move the mouse over it, all the while. A step goes on as ever, and an app that comes by itself goes back after
    // one wait.
    let moves = (0..9).map(|_| {
        scene();
        pass(&form, 1300);
        person::point_at(shown(other));
        person::moving(|| {
            let steps = serde_json::json!([{ "do": "click", "target": "News" }]);
            let (began, said) = (form.hands.now(), engine.act(&call, "Contract", &steps).text);
            println!("a step while they move the mouse: {:?}", form.hands.now().since(began));
            assert!(said.contains("1 confirmed"), "{said}");
            comes()
        })
    });
    let moves = median(moves.collect());

    println!(
        "noted after: a click heard already {slow:?}, an old click {old:?}, moves {moves:?}, letters {letters:?}"
    );
    assert!(
        [slow, old, letters].iter().all(|took| *took < NO_WAIT),
        "a click that was heard: {slow:?}, an old one: {old:?}, a letter just before: {letters:?}"
    );
    assert!(moves < ONE_WAIT, "moves: {moves:?}");
}
