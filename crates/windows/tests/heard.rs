//! A click of the person's that we may not have heard of yet is waited for, and nothing else is.
//! `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use hands::Hands;
use hands::contract::Stage;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, FindWindowExW, PostMessageW};
use windows::core::w;

mod person;
mod stage;
use person::{click_in, in_front, shown, switch_to};
use stage::{Form, at_full, folder, open, wait};

/// A wait for a click takes 70 ms if none comes.
const NO_WAIT: Duration = Duration::from_millis(35);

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

/// The app does nothing for two seconds.
fn nap(form: HWND) {
    // SAFETY: the names outlive the calls, and the message has no content.
    unsafe {
        let button = FindWindowExW(Some(form), None, w!("Button"), w!("Nap")).unwrap();
        PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0)).unwrap();
    }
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

    // Their app is busy as they press the button in it, and comes forward half a second later. It is theirs at once.
    let slow = (0..5).map(|_| {
        scene();
        nap(shown(other));
        pass(&form, 1500);
        person::hold_over(shown(other), shown(other));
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
        switch_to(shown(other));
        until(&form, "their app again", || in_front() == Some(theirs))
    });
    let old = median(old.collect());

    assert!(slow < NO_WAIT && old < NO_WAIT, "heard already: {slow:?}, an old click: {old:?}");
}
