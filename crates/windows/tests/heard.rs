//! A click of the person's that we haven't heard of yet is waited for, and nothing else is.
//! `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
//!
//! Three faults that must turn it red, on Server 2025 and on ARM:
//! - `choice::click_awaited` says no each time.
//! - It doesn't ask whether the click was heard already.
//! - `desk::mouse_button` says yes each time, as if a mouse button were always down.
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

/// They click in the app that a step works in from behind. It is in front, and looked at, before we hear of the click.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_click_that_isnt_heard_yet_counts() {
    let folder = folder("unheard");
    let form = open(&folder, 0, "form");
    let (theirs, other) = (form.front().unwrap(), form.hands.find("Contract").unwrap().run);
    let (engine, call) = at_full();
    let mut wrong = Vec::new();
    for round in 0..10 {
        // Up again before anybody asks for the button, or still down.
        let short = round % 2 == 0;
        switch_to(shown(theirs));
        wait(&form.hands, "their app", || form.hands.person().front.theirs == Some(theirs));
        pass(&form, 1300);
        engine.act(&call, "Contract", &serde_json::json!([{ "do": "click", "target": "News" }]));
        pass(&form, 100);
        let mut waited = false;
        unheard(|| {
            if short {
                click_in(shown(other));
            } else {
                person::hold_over(shown(other), shown(other));
            }
            wait(&form.hands, "the app they clicked in", || in_front() == Some(other));
            waited = form.hands.person().front.theirs != Some(other);
            pass(&form, 20);
        });
        pass(&form, 500);
        let (is, front) = (in_front(), form.hands.person().front);
        if !short {
            person::drop_it();
        }
        println!(
            "{round}, short {short}: not heard yet {waited}, in front {is:?}, {other} is what they clicked, {front:?}"
        );
        assert!(waited, "it was heard, so this shows nothing");
        if is != Some(other) || front.theirs != Some(other) {
            wrong.push((round, short));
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
        pass(&form, 50);
        assert_eq!(in_front(), Some(theirs), "it came forward too soon");
        wait(&form.hands, "the app they clicked in", || in_front() == Some(other));
        let took = until(&form, "the record", || form.hands.person().front.theirs == Some(other));
        person::drop_it();
        took
    });
    let slow = median(slow.collect());

    // They clicked a while ago, and their pointer lies over the app as it comes by itself. It goes back at once.
    let old = (0..9).map(|_| {
        scene();
        click_in(shown(theirs));
        pass(&form, 1300);
        person::point_at(shown(other));
        let since = form.hands.person().front.since;
        let began = form.hands.now();
        switch_to(shown(other));
        wait(&form.hands, "their app again", || {
            form.hands.person().front.since != since && in_front() == Some(theirs)
        });
        form.hands.now().since(began)
    });
    let old = median(old.collect());

    assert!(slow < NO_WAIT && old < NO_WAIT, "heard already: {slow:?}, an old click: {old:?}");
}
