//! An app has two windows, and the person writes in one of them. A key of the agent's never goes there, and does go to
//! the agent's own. `cargo test -p windows-hands -- --ignored` on a machine nobody is using.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::process::Command;
use std::time::{Duration, Instant};

use engine::claims::{DRAFT, ELSEWHERE, THEIRS};
use serde_json::json;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_END, VK_X};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

mod astray;
mod cursor;
mod drawn;
mod items;
mod person;
mod scene;
mod stage;
use person::tap;
use scene::*;
use stage::wait;

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_after_they_typed_in_the_agents_window() {
    let s = scene("typed");
    s.mine();
    s.they_click("Contract", FIELD);
    tap(VK_END);
    tap(VK_X);
    pause(300);
    kept(&s.key("backspace"), THEIRS, &[("Contract", "minex"), ("Theirs", "their words")]);
    // Until the agent uses it again.
    pause(2200);
    s.mine();
    went(&s.key("backspace"), "Contract", "min");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_after_only_coming_to_the_front() {
    let s = scene("front");
    // It is the app's first window from now on.
    s.they_click("Theirs", FIELD);
    s.they_leave();
    // So long ago that only the agent's own steps count.
    pause(2200);
    kept(&s.in_front(&["backspace"]), ELSEWHERE, &[("Theirs", "their words")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_front_is_taken_for_a_key_that_may_not_go() {
    let s = scene("behind");
    s.they_click("Theirs", FIELD);
    s.they_leave();
    pause(2200);
    let theirs = Watch::new(s.someone);
    // A key for text is judged sooner than the others.
    let out = ["backspace", "down"].map(|key| s.key(key));
    let stayed = theirs.stayed();
    out.iter().for_each(|out| kept(out, ELSEWHERE, &[("Theirs", "their words"), ("Contract", "")]));
    assert!(stayed, "the front was taken: {out:?}");
}

/// The app says only in front where its cursor is.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_from_behind_goes_into_the_agents_window() {
    let s = scene("lent");
    s.mine();
    s.they_click("Theirs", FIELD);
    s.they_leave();
    went(&s.key("backspace"), "Contract", "min");
    assert_eq!(text("Theirs"), "their words");
    // SAFETY: takes nothing.
    assert_eq!(unsafe { GetForegroundWindow() }, s.someone, "their window isn't in front again");
}

/// Between the question whose window it is and the key, theirs comes in front: again and again around the moment in which
/// the key goes. Return, since that takes longest: it is asked first which button it would press.
#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_into_theirs_that_comes_in_between() {
    let s = scene("between");
    // The app has the front all the while, by a click of the person's long before the agent came.
    s.they_click("Contract", FIELD);
    pause(2200);
    s.mine();
    let at = Instant::now();
    went(&s.key("return"), "Contract", "done");
    let (time, tries) = (at.elapsed(), 60);
    let (mut early, mut late, mut sent, mut wrong) = (Duration::ZERO, time, 0, Vec::new());
    let (mut told_as_done, mut told) = (false, 0);
    for n in 0..tries {
        // Before the first of these the key didn't go any more, and after the second it did.
        let around = (n % 16) * Duration::from_millis(2);
        let at = if n < 8 {
            (early + late) / 2
        } else {
            (early + around).saturating_sub(Duration::from_millis(16))
        };
        s.mine();
        s.comes("Contract");
        let theirs = window("Theirs").unwrap().0 as isize;
        let comes_then = std::thread::spawn(move || {
            std::thread::park_timeout(at);
            comes(HWND(theirs as _));
        });
        let out = s.key("return");
        comes_then.join().unwrap();
        pause(100);
        if text("Theirs") != "their words" {
            println!("theirs got try {n}, {at:?} after it began: {out}");
            wrong.push(n);
            told_as_done |= out.contains("1. confirmed");
            told += usize::from(out.contains(astray::TOLD));
            // SAFETY: the words are there for the whole call.
            unsafe {
                SendMessageW(
                    field("Theirs"),
                    WM_SETTEXT,
                    None,
                    Some(LPARAM(w!("their words").as_ptr() as isize)),
                )
            };
        }
        let went = text("Contract") == "done";
        sent += usize::from(went);
        if n < 8 {
            *(if went { &mut late } else { &mut early }) = at;
        }
    }
    println!(
        "a key takes {time:?} and goes after {early:?}; {sent} of {tries} went to the agent's window, {wrong:?} to theirs, and {told} of those were told"
    );
    assert!(sent > 0, "theirs always came too early");
    // Between the last look and the key lies a moment that can't be closed: 4 of 2,040 went to theirs, as docs/guard.md says. With 5 ms
    // more in it that was never less than 8 of 60.
    assert!(!told_as_done, "a key that went to theirs was told as confirmed");
    assert_eq!(told, wrong.len(), "the agent didn't hear of every key that went to theirs");
    assert!(wrong.len() <= 2, "{} of {tries} went to theirs", wrong.len());
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_into_a_dialog_they_opened() {
    let s = scene("dialog");
    s.mine();
    s.they_click("Contract", OPENS_A_DIALOG);
    s.is_there("Dialog");
    tap(VK_X);
    pause(300);
    kept(&s.key("backspace"), THEIRS, &[("Dialog", "x"), ("Contract", "mine")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_after_the_agents_window_was_closed() {
    let s = scene("closed");
    s.click("Opens now");
    let out = s.act(json!([{ "do": "type", "target": "Now", "text": "mine" }]));
    assert_eq!(text("Now"), "mine", "{out}");
    let out = s.in_front(&["ctrl+w", "backspace"]);
    assert!(window("Now").is_none(), "{out}");
    kept(&out, ELSEWHERE, &[("Theirs", "their words")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_after_a_click_closed_the_agents_window() {
    let s = scene("clicked");
    s.they_click("Contract", FIELD);
    pause(2200);
    s.click("Opens now");
    let out = s.act(json!([{ "do": "type", "target": "Now", "text": "mine" }]));
    assert_eq!(text("Now"), "mine", "{out}");
    let closed = s.click("Closes");
    assert!(window("Now").is_none(), "{closed}");
    s.is_there("Theirs");
    kept(&s.key("backspace"), ELSEWHERE, &[("Theirs", "their words")]);
}

/// They open it from their other app, so the app itself has seen no touch of theirs. It is new and empty, and the agent used nothing there.
#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_into_a_window_they_opened_from_another_app() {
    let s = scene("outside");
    s.they_click("Contract", FIELD);
    pause(2200);
    s.mine();
    s.they_leave();
    // SAFETY: windows of the test's form, and the words outlive the call. The number is that of "Opens now".
    unsafe {
        SendMessageW(window("Contract").unwrap(), WM_COMMAND, Some(WPARAM(2)), None);
        SendMessageW(field("Now"), WM_SETTEXT, None, Some(LPARAM(w!("").as_ptr() as isize)));
    }
    person::switch_to(window("Now").unwrap());
    s.is_there("Now");
    for key in ["space", "return"] {
        kept(&s.key(key), ELSEWHERE, &[("Now", ""), ("Contract", "mine")]);
    }
}

/// A window that is minimised is still open.
#[test]
#[ignore = "opens windows and takes the front"]
fn no_command_into_their_minimised_window() {
    let mut s = scene("minimised");
    s.ends();
    let file = s.folder.join("a.draft");
    s.form.apps.push(Command::new(s.folder.join("Contract.exe")).arg(file).spawn().unwrap());
    wait(&s.form.hands, "their window", || window("Contract").is_some());
    // SAFETY: a window of the test's form.
    let _ = unsafe { ShowWindow(window("Contract").unwrap(), SW_MINIMIZE) };
    s.they_leave();
    kept(&s.cut(), ELSEWHERE, &[("Contract", "their draft")]);
}

/// It was hidden, as on another desktop, when the agent came or since then. It is no new window once it shows again.
#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_into_their_window_that_was_hidden() {
    for before in [true, false] {
        let s = scene("hidden");
        let theirs = window("Theirs").unwrap();
        // SAFETY: windows of the test's form, and the words outlive the call.
        unsafe { SendMessageW(field("Theirs"), WM_SETTEXT, None, Some(LPARAM(w!("").as_ptr() as isize))) };
        s.they_click("Contract", FIELD);
        pause(2200);
        if !before {
            s.mine();
        }
        // SAFETY: as above.
        let _ = unsafe { ShowWindow(theirs, SW_HIDE) };
        s.mine();
        // SAFETY: as above.
        let _ = unsafe { ShowWindow(theirs, SW_SHOWNOACTIVATE) };
        s.comes("Theirs");
        kept(&s.key("return"), ELSEWHERE, &[("Theirs", ""), ("Contract", "mine")]);
    }
}

/// The app only hides a window that it closes, and shows the same one again when the person opens it.
#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_into_the_agents_window_once_they_opened_it_again() {
    let s = scene("shut");
    s.click("Opens now");
    let out = s.act(json!([{ "do": "type", "target": "Now", "text": "mine" }]));
    assert_eq!(text("Now"), "mine", "{out}");
    let now = window("Now").unwrap();
    // SAFETY: a window of the test's form.
    let _ = unsafe { ShowWindow(now, SW_HIDE) };
    s.engine.look(&s.call, Some("Contract"), None, None);
    s.they_click("Contract", FIELD);
    // SAFETY: as above.
    let _ = unsafe { ShowWindow(now, SW_SHOWNOACTIVATE) };
    s.comes("Now");
    kept(&s.key("return"), ELSEWHERE, &[("Now", "mine")]);
}

/// The very first thing in an app that was there already.
#[test]
#[ignore = "opens windows and takes the front"]
fn no_command_at_first() {
    let s = scene("first");
    s.they_click("Contract", FIELD);
    s.they_leave();
    pause(2200);
    let texts = [("Theirs", "their words"), ("Contract", "")];
    kept(&s.cut(), ELSEWHERE, &texts);
    pause(500);
    kept(ELSEWHERE, ELSEWHERE, &texts);
    s.mine();
    went(&s.cut(), "Contract", "");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_for_an_app_that_ran_before_it_was_started() {
    let s = scene("again");
    s.they_click("Theirs", FIELD);
    s.they_leave();
    pause(2200);
    let opened = s.opens("again");
    kept(&(s.in_front(&["backspace"]) + &opened), ELSEWHERE, &[("Theirs", "their words")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_key_into_a_text_that_a_new_start_brought_back() {
    let mut s = scene("draft");
    let opened = s.starts("draft");
    kept(&(s.in_front(&["backspace"]) + &opened), DRAFT, &[("Contract", "their draft")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_command_while_their_window_is_in_front() {
    let s = scene("cut");
    s.they_click("Theirs", FIELD);
    kept(&s.cut(), "FAILED", &[("Theirs", "their words")]);
    s.mine();
    s.they_click("Theirs", FIELD);
    pause(2200);
    kept(&s.cut(), "FAILED", &[("Theirs", "their words"), ("Contract", "mine")]);
    s.they_leave();
    pause(2200);
    s.mine();
    went(&s.cut(), "Contract", "");
    assert_eq!(text("Theirs"), "their words");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_goes_first_in_an_app_the_agent_started() {
    let mut s = scene("empty");
    let opened = s.starts("empty");
    went(&(s.in_front(&["space"]) + &opened), "Contract", " ");
}

/// Without asking for the front first. Where the cursor is, the app says only there.
#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_from_behind_goes_first_in_an_app_the_agent_started() {
    {
        let mut s = scene("behind-empty");
        let opened = s.starts("empty");
        s.they_leave();
        went(&(s.key("space") + &opened), "Contract", " ");
    }
    let mut s = scene("behind-draft");
    let opened = s.starts("draft");
    s.they_leave();
    kept(&(s.key("backspace") + &opened), DRAFT, &[("Contract", "their draft")]);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn return_goes_into_a_dialog_that_opened_late() {
    let s = scene("late");
    s.they_click("Contract", FIELD);
    pause(2200);
    s.click("Opens a dialog");
    s.is_there("Dialog");
    went(&s.key("return"), "Dialog", "done");
}

#[test]
#[ignore = "opens windows and takes the front"]
fn a_key_goes_into_a_window_the_agent_opened_with_a_key() {
    let s = scene("new");
    s.they_click("Contract", FIELD);
    pause(2200);
    s.mine();
    let opened = s.key("ctrl+n");
    s.is_there("New");
    went(&(s.key("space") + &opened), "New", " ");
    assert_eq!((text("Contract").as_str(), text("Theirs").as_str()), ("mine", "their words"));
}

/// One that only works in front: the front is lent to the agent's window, and not to the app's first.
#[test]
#[ignore = "opens windows and takes the front"]
fn after_a_key_that_needs_the_front_all_lies_as_before() {
    let s = scene("order");
    s.they_click("Theirs", FIELD);
    s.they_leave();
    pause(2500);
    s.mine();
    // The app's first window isn't the agent's.
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: windows of the test's form.
    unsafe { SetWindowPos(window("Contract").unwrap(), window("Theirs"), 0, 0, 0, 0, how) }.unwrap();
    pause(300);
    let before = order();
    went(&s.key("shift+backspace"), "Contract", "min");
    assert_eq!(text("Theirs"), "their words");
    // SAFETY: takes nothing.
    assert_eq!(unsafe { GetForegroundWindow() }, s.someone, "their window isn't in front again");
    assert_eq!(order(), before, "the app's windows lie another way");
}
