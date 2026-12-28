//! Keys that put in text or take some out go only where it is known what has the cursor, whatever the menu calls them.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::Desk;
use engine::receipt::Receipt;
use engine::rules::{Caller, Level};
use hands::fake::{Does, FakeApp, w};
use hands::{Action, Id, Role};

const WINDOW: Option<Id> = Some(Id(1001));
const NOTE: Option<Id> = Some(Id(1002));
const PASSWORD: Option<Id> = Some(Id(1003));
const TEXT: [&str; 13] = [
    "a",
    "7",
    "/",
    "shift+a",
    "alt+a",
    "ctrl+alt+e",
    "space",
    "backspace",
    "delete",
    "cmd+backspace",
    "cmd+v",
    "ctrl+y",
    "cmd+x",
];

/// An app that says where its cursor is after so long in front, if it isn't there from the start.
fn app(cursor: Option<Id>, says: Option<u64>) -> FakeApp {
    let widgets = vec![
        w(Role::Window, "Notes"),
        w(Role::Field, "Note").holds("abc"),
        w(Role::Field, "Password").secret().holds("abc"),
    ];
    let mut app = FakeApp::new(1, "Notes", widgets);
    (app.focus, app.mum) = (cursor, says);
    app
}

fn desk(app: FakeApp, level: Level) -> Desk {
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::known(Caller::at(level));
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

/// What was pressed or chosen, however it was judged.
fn done(desk: &Desk) -> usize {
    let any = |a: &Action| matches!(a, Action::Keys(..) | Action::Menu(_));
    desk.fake.world().journal.iter().filter(|e| any(&e.action)).count()
}

#[test]
fn text_goes_only_where_the_cursor_is_known_to_be() {
    let never = Some(1_000);
    for level in [Level::Full, Level::Ask] {
        for key in TEXT {
            for (cursor, says, goes) in [
                (NOTE, None, true),
                (NOTE, Some(15), true),
                (NOTE, never, false),
                (PASSWORD, never, false),
                (WINDOW, never, false),
                (None, None, false),
                // Something in it may have it all the same.
                (WINDOW, None, false),
                (WINDOW, Some(15), false),
            ] {
                let desk = desk(app(cursor, says), level);
                let out = desk.does(&[("press", key, "")]);
                let what = format!("{key} {cursor:?} {says:?} {level:?}: {}", out.text);
                assert_eq!(done(&desk), usize::from(goes), "{what}");
                assert_eq!(!out.failed, goes, "{what}");
                if !goes {
                    assert!(matches!(out.receipts[0], Receipt::Refused(_)), "{what}");
                    assert!(out.text.contains("Click the control first, or use a menu item"), "{what}");
                    assert!(out.borrowed.len() <= 1, "{what}");
                    assert_eq!(desk.fake.world().apps[0].widgets[1].knows.value, "abc", "{what}");
                }
            }
        }
    }
}

/// The key can stand beside a menu item in any language, or for something with no word for it.
#[test]
fn it_is_the_key_that_counts_and_not_the_name_beside_it() {
    for (name, keys) in
        [("Bearbeiten > Ausschneiden", "cmd+x"), ("Muokkaa > Liitä", "cmd+v"), ("Edit > Clear", "cmd+delete")]
    {
        for (cursor, says) in [(PASSWORD, Some(1_000)), (NOTE, Some(1_000)), (None, None)] {
            let app = app(cursor, says).item(name, keys, vec![Does::Record("done".into())], false);
            let desk = desk(app, Level::Full);
            let out = desk.does(&[("press", keys, "")]);
            assert!(matches!(out.receipts[0], Receipt::Refused(_)), "{name}: {}", out.text);
            assert!(desk.record().is_empty() && done(&desk) == 0, "{name}: {}", out.text);
        }
        let app = app(NOTE, Some(15)).item(name, keys, vec![Does::Record("done".into())], false);
        let desk = desk(app, Level::Full);
        let out = desk.does(&[("press", keys, ""), ("front", "", "")]);
        assert!(!out.failed && desk.record() == ["done"], "{name}: {}", out.text);
    }
}

/// Keys that put no text anywhere need no cursor.
#[test]
fn all_others_still_go() {
    for (key, item) in [("cmd+s", true), ("cmd+s", false), ("escape", false), ("cmd+c", false)] {
        for (cursor, says) in [(NOTE, Some(1_000)), (None, None)] {
            let mut app = app(cursor, says);
            if item {
                app = app.item("File > Save", key, vec![Does::Record("saved".into())], true);
            }
            let desk = desk(app, Level::Full);
            let out = desk.does(&[("press", key, "")]);
            assert!(!out.failed && done(&desk) == 1, "{key} {cursor:?}: {}", out.text);
            // What it takes to be in front, and no waiting for a cursor.
            let long = out.borrowed.iter().any(|b| b.took > std::time::Duration::from_millis(100));
            assert!(out.borrowed.len() <= 1 && !long, "{key} {cursor:?}: {:?}", out.borrowed);
        }
    }
}

/// The step before says nothing for the one after it.
#[test]
fn each_step_is_judged_by_its_own_keys() {
    let app = |says| {
        let undo = vec![Does::Record("undone".into())];
        app(NOTE, Some(says)).item("Edit > Undo", "", undo, false)
    };
    let undo = ("menu", "Edit > Undo", "");
    let first = desk(app(15), Level::Full);
    let out = first.does(&[("press", "a", ""), undo]);
    assert!(!out.failed && first.record() == ["undone"] && out.borrowed.len() == 1, "{}", out.text);
    let never = desk(app(1_000), Level::Full);
    let out = never.does(&[undo]);
    assert!(!out.failed && never.record() == ["undone"] && out.borrowed.is_empty(), "{}", out.text);
}

/// An app may name its window first, and a moment later what is in it.
#[test]
fn the_first_answer_need_not_be_the_last() {
    for (then, goes) in [(NOTE, true), (PASSWORD, false)] {
        let desk = desk(app(WINDOW, Some(0)), Level::Full);
        let looks = std::cell::Cell::new(0);
        let moves = || {
            let mut world = desk.fake.world();
            looks.set(looks.get() + u32::from(world.is_lent()));
            if looks.get() == 4 {
                world.apps[0].focus = then;
            }
            false
        };
        let steps = serde_json::json!([{"do": "press", "target": "a"}]);
        let out = desk.engine.act(&engine::Call { cancelled: &moves, ..desk.call() }, "Notes", &steps);
        assert!(looks.get() >= 4 && done(&desk) == usize::from(goes), "{then:?}: {}", out.text);
    }
}

/// What works instead, or that nothing does.
#[test]
fn an_app_that_shows_nothing_is_told_to_take_no_keys() {
    let only = "Only a menu item can.";
    for (inside, loading, nothing) in [
        (vec![], false, true),
        (vec![w(Role::Button, "close window"), w(Role::Text, "Ready")], false, true),
        (vec![], true, false),
        (vec![w(Role::Button, "Bold")], false, false),
    ] {
        let widgets = [vec![w(Role::Window, "Canvas")], inside].concat();
        let mut app = FakeApp::new(1, "Canvas", widgets);
        (app.focus, app.cut) = (WINDOW, loading);
        let desk = desk(app, Level::Full);
        let out = desk.does(&[("press", "a", "")]);
        assert!(matches!(out.receipts[0], Receipt::Refused(_)), "{}", out.text);
        assert_eq!(out.text.contains(only), nothing, "{}", out.text);
        assert_eq!(out.text.contains("Click the control first"), !nothing, "{}", out.text);
    }
}

/// Return may use something in it that nobody sees, whatever the window is called. Keys that put no text anywhere go on.
#[test]
fn return_is_asked_about_where_only_the_window_is_named() {
    for (key, asks) in [("return", 1), ("escape", 0), ("cmd+s", 0), ("down", 0)] {
        let mut app = FakeApp::new(1, "Notes", vec![w(Role::Window, "Settings"), w(Role::Field, "Note")]);
        app.focus = WINDOW;
        let desk = desk(app, Level::Ask);
        let out = desk.does(&[("press", key, "")]);
        assert_eq!(desk.person.asked.lock().unwrap().len(), asks, "{key}: {}", out.text);
        assert!(!out.failed && done(&desk) == 1, "{key}: {}", out.text);
    }
}
