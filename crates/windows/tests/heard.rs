//! A click of the person's that we haven't heard of yet is waited for, and nothing else is.
//! `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
//!
//! Three faults that must turn it red, on Server 2025 and on ARM:
//! - `choice::click_awaited` says no each time.
//! - It doesn't ask whether the click was heard already.
//! - `ears::unheard` says yes each time.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_APP};

mod person;
mod stage;
use person::{click_in, in_front, shown, switch_to};
use stage::{Form, at_full, folder, open, wait};

/// A wait for a click takes 70 ms if none comes. To bring the app and have it go back takes some 40 ms on a slow machine.
const NO_WAIT: Duration = Duration::from_millis(60);
const ONE_WAIT: Duration = Duration::from_millis(130);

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
fn unheard(does: impl FnOnce()) {
    // SAFETY: a thread of this program, and it goes on whatever happens in between. It waits for a message just now, so
    // it holds nothing that others need.
    unsafe {
        let ears = OpenThread(THREAD_SUSPEND_RESUME, false, person::ears()).unwrap();
        assert!(SuspendThread(ears) != u32::MAX, "it can't be held");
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
    for round in 0..std::env::var("ROUNDS").map_or(12, |r| r.parse().unwrap()) {
        let how = ["quick", "held", "after a move of ours", "before a move of ours"][round % 4];
        switch_to(shown(theirs));
        wait(&form.hands, "their app", || form.hands.person().front.theirs == Some(theirs));
        pass(&form, 1300);
        engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
        pass(&form, 100);
        let mut waited = false;
        unheard(|| {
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
    let slow = (0..5).map(|_| {
        scene();
        // The click that the last round ended with is over.
        pass(&form, 1100);
        slow_once(shown(other));
        person::hold_over(shown(other), shown(other));
        // Letting go isn't a click, and we don't note it.
        pass(&form, 50);
        person::drop_it();
        assert_eq!(in_front(), Some(theirs), "it came forward too soon");
        wait(&form.hands, "the app they clicked in", || in_front() == Some(other));
        until(&form, "the record", || form.hands.person().front.theirs == Some(other))
    });
    let slow = median(slow.collect());

    // They clicked a while ago, and their pointer lies over the app as it comes by itself. It goes back at once.
    let comes = || {
        let since = form.hands.person().front.since;
        let began = form.hands.now();
        switch_to(shown(other));
        wait(&form.hands, "their app again", || {
            form.hands.person().front.since != since && in_front() == Some(theirs)
        });
        form.hands.now().since(began)
    };
    let old = (0..9).map(|_| {
        scene();
        click_in(shown(theirs));
        pass(&form, 1300);
        person::point_at(shown(other));
        comes()
    });
    let old = median(old.collect());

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

    println!("sent back after: a click heard already {slow:?}, an old click {old:?}, moves {moves:?}");
    assert!(slow < NO_WAIT && old < NO_WAIT, "heard already: {slow:?}, an old click: {old:?}");
    assert!(moves < ONE_WAIT, "moves: {moves:?}");
}

/// How late a click is heard, and with how long a hold the app still stays. For numbers only.
#[test]
#[ignore = "measures"]
fn measures_delay() {
    let folder = folder("delay");
    let form = open(&folder, 0, "form");
    let theirs = form.front().unwrap();
    let cores = std::thread::available_parallelism().unwrap().get();
    for load in [0, cores, cores * 4] {
        let over = std::sync::atomic::AtomicBool::new(false);
        let mut all = std::thread::scope(|s| {
            for _ in 0..load {
                s.spawn(|| while !over.load(std::sync::atomic::Ordering::Relaxed) { std::hint::spin_loop() });
            }
            let all = (0..400).map(|_| {
                pass(&form, 130);
                let began = form.hands.now();
                click_in(shown(theirs));
                while form.hands.person().idle > Duration::from_millis(100) {}
                form.hands.now().since(began)
            }).collect::<Vec<_>>();
            over.store(true, std::sync::atomic::Ordering::Relaxed);
            all
        });
        all.sort();
        println!("DELAY {load} busy threads on {cores} cores: median {:?}, 95 of 100 {:?}, the last five {:?}, of {}", all[200], all[380], &all[395..], all.len());
    }
}

#[test]
#[ignore = "measures"]
fn measures_holds() {
    let folder = folder("holds");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    for hold in [40, 60, 70, 80, 90, 120, 500] {
        let stayed = (0..10).filter(|_| {
            switch_to(shown(theirs));
            wait(&form.hands, "their app", || form.hands.person().front.theirs == Some(theirs));
            pass(&form, 1300);
            engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
            pass(&form, 100);
            let mut gone = None;
            unheard(|| {
                click_in(shown(other));
                wait(&form.hands, "the app they clicked in", || in_front() == Some(other));
                form.hands.person();
                let began = form.hands.now();
                while form.hands.now().since(began) < Duration::from_millis(hold) {
                    if gone.is_none() && in_front() != Some(other) { gone = Some(form.hands.now().since(began)); }
                    std::thread::yield_now();
                }
            });
            pass(&form, 400);
            println!("hold {hold}: left the front after {gone:?}");
            in_front() == Some(other)
        }).count();
        println!("HOLD {hold} ms: stayed {stayed} of 10");
    }
}
