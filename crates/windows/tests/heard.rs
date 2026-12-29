//! A click of the person's that we haven't heard of yet is waited for, and nothing else is.
//! `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
//!
//! Four faults that must turn it red, on Server 2025 and on ARM:
//! - `choice::click_awaited` says no each time.
//! - It doesn't ask whether the app would be sent back at all.
//! - `ears::unheard` says yes each time.
//! - `ears::hands` notes a key as it does a move.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_X;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_APP};
use windows_hands::Windows;

mod person;
mod stage;
use person::{click_in, in_front, shown, switch_to};
use stage::{Form, at_full, folder, open, wait};

/// A wait for a click takes 70 ms if nothing is heard, and 35 if it can have come in the same step of the clock as the last that
/// was heard.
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
    // In turns, they type before it. A letter is heard, and calls no app, so it holds up nothing.
    let (mut old, mut letters) = (Vec::new(), Vec::new());
    for round in 0..18 {
        scene();
        click_in(shown(theirs));
        pass(&form, 1300);
        person::point_at(shown(other));
        if round % 2 == 0 {
            pass(&form, 100);
            old.push(comes());
        } else {
            person::tap(VK_X);
            letters.push(comes());
        }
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
        "sent back after: a click heard already {slow:?}, an old click {old:?}, moves {moves:?}, letters {letters:?}"
    );
    // It is only noted, and nothing comes or goes.
    assert!(
        slow < Duration::from_millis(10) && old < NO_WAIT,
        "heard already: {slow:?}, an old click: {old:?}"
    );
    assert!(letters < old + Duration::from_millis(15), "letters: {letters:?}, and without {old:?}");
    assert!(moves < ONE_WAIT, "moves: {moves:?}");
}

/// A move of ours is heard, then they click in the same step of the clock, and that is heard only so much later.
#[test]
#[ignore = "measuring"]
fn in_the_same_step() {
    let folder = folder("step");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    for ms in [0, 20, 30, 40, 60] {
        let (mut stayed, mut rounds, mut tries) = (0, 0, 0);
        while rounds < 30 && tries < 90 {
            tries += 1;
            switch_to(shown(theirs));
            wait(&form.hands, "their app", || form.hands.person().front.theirs == Some(theirs));
            pass(&form, 1300);
            engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
            pass(&form, 100);
            person::point_at(shown(other));
            pass(&form, 100);
            // SAFETY: opens a thread of this program, and is closed below.
            let ears = unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, person::ears()).unwrap() };
            // Just as a step of the clock begins.
            // SAFETY: takes nothing.
            let tick = || unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
            let from = tick();
            while tick() == from {}
            person::move_by_nothing();
            // It is noted a little later than it is sent.
            pass(&form, 3);
            let moved = person::last_input();
            // SAFETY: as above.
            assert!(unsafe { SuspendThread(ears) } != u32::MAX);
            person::click_in(shown(other));
            let same = person::last_input() == moved;
            let clicked = form.hands.now();
            while form.hands.now() < clicked + Duration::from_millis(ms) {}
            // SAFETY: as above.
            unsafe {
                assert!(ResumeThread(ears) != u32::MAX);
                CloseHandle(ears).unwrap();
            }
            pass(&form, 500);
            let stays = in_front() == Some(other);
            println!("STEP held back {ms} ms, same step {same}, stayed {stays}");
            if same {
                rounds += 1;
                stayed += u32::from(stays);
            }
        }
        println!("STEPS held back {ms} ms: stayed {stayed} of {rounds}, {tries} tries");
    }
}

#[test]
#[ignore = "measuring"]
fn letters_that_land() {
    let folder = folder("land");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let keys = || {
        std::fs::read_to_string(format!("{}.keys", form.book.display())).unwrap_or_default().lines().count()
    };
    let (mut landed, mut stays) = (0, Vec::new());
    let typed = std::sync::atomic::AtomicUsize::new(0);
    for round in 0..40u64 {
        switch_to(shown(theirs));
        wait(&form.hands, "their app", || form.hands.person().front.theirs == Some(theirs));
        engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
        pass(&form, 1300);
        person::point_at(shown(other));
        let before = keys();
        let over = std::sync::atomic::AtomicBool::new(false);
        let mut stay = Duration::ZERO;
        std::thread::scope(|s| {
            s.spawn(|| {
                while !over.load(std::sync::atomic::Ordering::SeqCst) {
                    person::tap(VK_X);
                    typed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    std::thread::park_timeout(Duration::from_millis(110));
                }
            });
            pass(&form, 300 + round * 7);
            switch_to(shown(other));
            let came = form.hands.now();
            let end = came + Duration::from_millis(400);
            while form.hands.now() < end {
                if in_front() == Some(other) {
                    stay = form.hands.now().since(came);
                }
            }
            over.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        landed += keys() - before;
        stays.push(stay);
    }
    stays.sort();
    println!("LETTERS landed {landed} of {typed:?} typed in 40 rounds, in front for {stays:?}");
}

/// Each kind of key: what the clock says of it is printed as it is heard.
#[test]
#[ignore = "measuring"]
fn keys_and_the_clock() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_MENU, VK_TAB};
    let folder = folder("clock");
    let form = open(&folder, 0, "form");
    let theirs = form.front().unwrap();
    for _ in 0..60 {
        switch_to(shown(theirs));
        println!("KIND letter");
        person::tap(VK_X);
        pass(&form, 60);
        println!("KIND held");
        for _ in 0..8 {
            person::press(VK_X, false);
            pass(&form, 30);
        }
        person::press(VK_X, true);
        pass(&form, 60);
        println!("KIND Alt+Tab");
        person::press(VK_MENU, false);
        person::tap(VK_TAB);
        person::press(VK_MENU, true);
        pass(&form, 700);
        println!("KIND none");
    }
}
