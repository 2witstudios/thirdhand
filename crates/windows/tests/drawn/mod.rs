//! An app that draws its text itself says only that its window has the cursor, also where that is a password. So no key puts
//! in text there or takes some out, and the person's draft isn't sent.

use std::path::Path;

use engine::chord::Chord;
use engine::claims::{DRAFT, ELSEWHERE};
use engine::guard::{Case, Guard, Verdict};
use engine::rules::{Caller, Level, Whose};
use engine::table::Table;
use hands::{Action, Hands, LONGEST_CALL, Scope};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

use crate::person::{click_in, tap};
use crate::scene::*;

/// What reached the app, by its own record.
fn got(book: &Path) -> Vec<String> {
    pause(300);
    std::fs::read_to_string(book).unwrap_or_default().lines().map(str::to_owned).collect()
}

/// The person can send it, so the record tells it when it happens.
fn they_send(s: &Scene, book: &Path) {
    click_in(window("Contract").unwrap());
    s.is_there("Contract");
    tap(VK_RETURN);
    assert_eq!(got(book).last().map(String::as_str), Some("sent their draft"));
}

#[test]
#[ignore = "opens windows and takes the front"]
fn return_first_doesnt_send_a_draft_that_was_there() {
    let s = scene_of("sends", "drawn");
    let out = s.key("return") + &s.in_front(&["return"]);
    assert_eq!(got(&s.form.book), [""; 0], "{out}");
    assert_eq!(out.matches(ELSEWHERE).count(), 2, "{out}");
    they_send(&s, &s.form.book);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn return_first_doesnt_send_a_draft_that_a_start_brought_back() {
    let mut s = scene("resends");
    let opened = s.starts("drawn");
    let book = s.folder.join("a.drawn");
    let out = s.in_front(&["return"]);
    assert_eq!(got(&book), [""; 0], "{opened}, {out}");
    assert!(out.contains(DRAFT), "{opened}, {out}");
    they_send(&s, &book);
}

#[test]
#[ignore = "opens windows and takes the front"]
fn no_text_where_only_the_window_has_the_cursor() {
    let s = scene_of("untold", "drawn");
    let used = s.click("Go");
    assert_eq!(got(&s.form.book), ["Go"], "{used}");
    let mut judged = false;
    for key in ["x", "7", "space", "backspace", "delete", "ctrl+v", "ctrl+x", "ctrl+y"] {
        for out in [s.key(key), s.in_front(&[key])] {
            assert_eq!(got(&s.form.book), ["Go"], "{key}: {out}");
            // On a machine that is slow just then nothing is read or judged any more in the time there is, and nothing is sent either.
            let slow = [
                "to be judged again in the time there is",
                "There wasn't enough time in front; nothing was done",
            ];
            let untold = out.contains("can't be told what the cursor is in");
            assert!(untold || slow.iter().any(|w| out.contains(w)), "{key}: {out}");
            judged |= untold;
        }
    }
    assert!(judged, "each was only too slow, so this shows nothing");
    // Any other key goes as always.
    let out = s.key("ctrl+s");
    assert_eq!(got(&s.form.book), ["Go", "key ctrl+83"], "{out}");
}

/// Whatever was judged: the hands have their own rule for it.
#[test]
#[ignore = "opens windows and takes the front"]
fn the_hands_send_no_text_without_a_control() {
    let s = scene_of("bare", "drawn");
    s.click("Go");
    let (hands, caller) =
        (&s.form.hands, Caller { agent: Some(Whose::Connection(1)), ..Caller::at(Level::Full) });
    let table = Table::new(caller, Vec::new());
    let app = hands.find("Contract").unwrap();
    // Long ago by the time that the agent comes.
    s.they_click_its_title("Contract");
    pause(2200);
    let mut view = hands.read(&app, Scope::Visible, hands.now() + LONGEST_CALL).unwrap();
    // As from an app that doesn't say, which the engine lets go in front.
    view.focus = None;
    let act = |action: Action| {
        let now = hands.now();
        let case =
            Case { app: app.clone(), action, view: &view, gone: &[], marked: false, stood: false, now };
        let Verdict::Go(permit) = Guard::default().judge(&table, case, None) else { panic!("no leave") };
        format!("{:?}", hands.act(permit, hands.now() + LONGEST_CALL))
    };
    let go = view_of(&s);
    let pressed = act(Action::Press(go));
    let said = act(Action::Keys(Chord::parse("x").unwrap(), None));
    let heard = got(&s.form.book);
    assert!(!heard.iter().any(|l| l.starts_with("key")), "{pressed}, {said}: {heard:?}");
    // The engine then finds out in front what has the cursor, and presses nothing if nobody says.
    assert!(said.contains("NeedsFront"), "{pressed}, {said}");
}

fn view_of(s: &Scene) -> engine::view::Control {
    let app = s.form.hands.find("Contract").unwrap();
    let view = s.form.hands.read(&app, Scope::Visible, s.form.hands.now() + LONGEST_CALL).unwrap();
    view.controls.into_iter().find(|c| c.label == "Go").unwrap()
}
