//! Some apps don't say from behind where their cursor is. In front it is known, and a key is judged by that.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::Desk;
use engine::receipt::Receipt;
use engine::rules::{Answer, Caller, Level, Rule, What};
use hands::fake::{Does, FakeApp, w};
use hands::{Action, Id, Kind, Place, Role};

const NOTE: u64 = 1002;
const PASSWORD: u64 = 1003;
const DELETE: u64 = 1004;
const PUBLISH: u64 = 1005;
const FRONT: (&str, &str, &str) = ("front", "", "");
const SPACE: (&str, &str, &str) = ("press", "space", "");

/// An app that says it only in front, with the cursor in this control.
fn mum(cursor: u64, level: Level) -> Desk {
    let did = |what: &str| vec![Does::Record(what.into())];
    let mut app = FakeApp::new(
        1,
        "Notes",
        vec![
            w(Role::Window, "Notes"),
            w(Role::Field, "Note").holds("abc"),
            w(Role::Field, "Password").secret().holds("abc"),
            w(Role::Button, "Delete account").does(did("deleted")),
            w(Role::Button, "Publish").does(did("published")),
        ],
    )
    .item("File > Save", "cmd+s", did("saved"), true)
    .item("Edit > Paste", "cmd+v", did("pasted"), false)
    .item("Edit > Undo", "", did("undone"), false);
    (app.focus, app.mum) = (Some(Id(cursor)), Some(0));
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::known(Caller::at(level));
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

/// What the keys that were pressed landed on.
fn landed(desk: &Desk) -> Vec<Option<Id>> {
    let world = desk.fake.world();
    let keys = world.journal.iter().filter(|e| matches!(e.action, Action::Keys(..)));
    keys.map(|e| e.action.control().map(|c| c.id)).collect()
}

fn asked(desk: &Desk) -> Vec<String> {
    desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect()
}

#[test]
fn a_key_goes_where_the_cursor_is_seen_to_be_in_front() {
    let end = ("press", "backspace", "");
    for (steps, borrowed) in [(&[FRONT, end][..], 2), (&[end], 1)] {
        let desk = mum(NOTE, Level::Full);
        let out = desk.does(steps);
        assert!(!out.failed && landed(&desk) == [Some(Id(NOTE))], "{}", out.text);
        assert_eq!(desk.fake.world().apps[0].widgets[1].knows.value, "ab", "{}", out.text);
        // In the first borrowing, and without a question.
        assert!(out.borrowed.len() == borrowed && asked(&desk).is_empty(), "{}", out.text);
    }
}

#[test]
fn what_is_never_allowed_there_is_refused() {
    let never = Rule {
        id: "no".into(),
        answer: Answer::Never,
        what: Some(What::Delete),
        place: None,
        control: None,
        exactly: None,
        until: None,
        times: None,
    };
    for (cursor, key) in [(PASSWORD, "a"), (DELETE, "space")] {
        for level in [Level::Full, Level::Ask] {
            let mut desk = mum(cursor, level);
            desk.caller.layers[0].rules.push(never.clone());
            let out = desk.does(&[FRONT, ("press", key, "")]);
            assert!(matches!(out.receipts[1], Receipt::Refused(_)), "{key}: {}", out.text);
            assert!(landed(&desk).is_empty() && desk.record().is_empty(), "{key}: {}", out.text);
        }
    }
}

#[test]
fn the_person_is_asked_with_its_name() {
    for steps in [&[FRONT, SPACE][..], &[SPACE]] {
        let desk = mum(PUBLISH, Level::Ask);
        let out = desk.does(steps);
        let asked = asked(&desk);
        assert!(asked.len() == 1 && asked[0].contains("Publish"), "{asked:?}");
        assert!(!out.failed && desk.record() == ["published"], "{}", out.text);
    }
}

/// Nobody is asked about a letter or a paste before it is known where it would go, nor where nobody can allow it.
#[test]
fn a_key_for_text_is_asked_about_once_it_is_known_where_it_goes() {
    for (key, cursor, asks) in
        [("a", Some(NOTE), 0), ("a", Some(PUBLISH), 1), ("a", None, 0), ("cmd+v", Some(NOTE), 0)]
    {
        let desk = mum(NOTE, Level::Ask);
        desk.fake.world().apps[0].focus = cursor.map(Id);
        let out = desk.does(&[("press", key, "")]);
        assert_eq!(asked(&desk).len(), asks, "{key} {cursor:?}: {:?}", asked(&desk));
        assert_eq!(out.failed, cursor.is_none(), "{key} {cursor:?}: {}", out.text);
    }
}

/// On a slow machine there is no time left in front to judge the key once more. The reason is the same.
#[test]
fn the_reason_is_the_cursor_also_where_time_is_short() {
    for thinks in [0, 20, 40, 60] {
        for level in [Level::Full, Level::Ask] {
            for key in ["a", "space"] {
                let desk = mum(NOTE, level);
                desk.fake.world().apps[0].mum = Some(1_000);
                desk.fake.world().thinks = thinks;
                let out = desk.does(&[FRONT, ("press", key, "")]);
                assert!(landed(&desk).is_empty(), "{thinks} {key}: {}", out.text);
                assert!(
                    out.text.contains("can't be told what the cursor is in"),
                    "{thinks} {key}: {}",
                    out.text
                );
            }
        }
    }
}

/// It is done to what has the cursor too.
#[test]
fn so_is_a_menu_item() {
    let desk = mum(NOTE, Level::Ask);
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(!out.failed && desk.record() == ["saved"], "{}", out.text);
}

const PASTE: (&str, &str, &str) = ("press", "cmd+v", "");

/// It would work from behind, without anybody knowing where the text goes.
#[test]
fn a_paste_goes_only_where_the_cursor_is_seen_to_be() {
    // After so long in front it says where that is, or not in time.
    for (says, told) in [(0, true), (15, true), (40, true), (1_000, false)] {
        for level in [Level::Full, Level::Ask] {
            for steps in [&[PASTE][..], &[("menu", "Edit > Paste", "")], &[FRONT, PASTE]] {
                for cursor in [NOTE, PASSWORD] {
                    let desk = mum(cursor, level);
                    desk.fake.world().apps[0].mum = Some(says);
                    let out = desk.does(steps);
                    let fine = told && cursor == NOTE;
                    assert_eq!(desk.record() == ["pasted"], fine, "{says} {cursor}: {}", out.text);
                    let last = out.receipts.last().unwrap();
                    assert!(fine || matches!(last, Receipt::Refused(_)), "{says} {cursor}: {}", out.text);
                    assert!(fine || out.text.contains("cursor is"), "{says} {cursor}: {}", out.text);
                }
            }
        }
    }
}

/// Where nothing has the cursor there is nowhere to paste to, and nobody could tell that from one that isn't said.
#[test]
fn nothing_is_pasted_where_no_cursor_is_said() {
    let desk = mum(NOTE, Level::Full);
    (desk.fake.world().apps[0].focus, desk.fake.world().apps[0].mum) = (None, None);
    let out = desk.does(&[PASTE]);
    assert!(matches!(out.receipts[0], Receipt::Refused(_)) && desk.record().is_empty(), "{}", out.text);
}

/// Only what is done where the cursor is needs the front for it.
#[test]
fn what_works_from_behind_stays_there() {
    let desk = mum(NOTE, Level::Full);
    let out = desk.does(&[("menu", "Edit > Undo", ""), ("click", "Publish", ""), ("type", "Note", "x")]);
    assert!(!out.failed && out.borrowed.is_empty(), "{}", out.text);
    // As the front came for saving, its app changed what the step before filled in. That is set right from behind.
    let desk = mum(NOTE, Level::Full);
    desk.fake.world().coming = vec![Does::Say(2, "other".into())];
    let out = desk.does(&[("type", "Note", "Ana"), ("press", "cmd+s", "")]);
    let world = desk.fake.world();
    let written = || world.journal.iter().filter(|e| matches!(e.action, Action::Write(..)));
    let lent = |at| world.borrowed.iter().any(|(from, took)| *from <= at && at < *from + *took);
    assert!(written().count() > 1 && !written().any(|e| lent(e.asked)), "{}", out.text);
}

/// Each step finds out for itself.
#[test]
fn the_cursor_of_an_earlier_step_is_not_gone_by() {
    let desk = mum(PUBLISH, Level::Ask);
    let steps = [SPACE, ("click", "Note", ""), ("press", "backspace", "")];
    let out = desk.does(&steps);
    assert_eq!(landed(&desk), [Some(Id(PUBLISH)), Some(Id(NOTE))], "{}", out.text);
    assert!(!out.text.contains("It has the cursor"), "{}", out.text);
    // A space in a field needs no question, and the one for the first step isn't asked again.
    let desk = mum(PUBLISH, Level::Ask);
    let out = desk.does(&[SPACE, ("click", "Note", ""), SPACE]);
    assert_eq!(landed(&desk), [Some(Id(PUBLISH)), Some(Id(NOTE))], "{}", out.text);
    assert_eq!(asked(&desk).len(), 1, "{:?}", asked(&desk));
}

/// Wherever the cursor goes meanwhile, nothing is pressed that wasn't asked about.
#[test]
fn a_cursor_that_moves_on_is_asked_about_again() {
    // The first time is for `front` itself.
    for (is_mum, lent) in [(false, 2), (true, 2), (true, 3)] {
        let desk = mum(NOTE, Level::Ask);
        desk.fake.world().apps[0].focus = Some(Id(DELETE));
        desk.fake.world().apps[0].mum = is_mum.then_some(0);
        let moves = || {
            let mut world = desk.fake.world();
            if world.asked.len() == lent {
                world.apps[0].focus = Some(Id(PUBLISH));
            }
            false
        };
        let steps = serde_json::json!([{"do": "front"}, {"do": "press", "target": "space"}]);
        let call = engine::Call { cancelled: &moves, ..desk.call() };
        let out = desk.engine.act(&call, "Notes", &steps);
        let named = asked(&desk).iter().any(|what| what.contains("Publish"));
        assert!(!desk.record().contains(&"deleted".into()), "{is_mum} {lent}: {}", out.text);
        assert_eq!(desk.record() == ["published"], named, "{is_mum} {lent}: {}", out.text);
    }
}

/// Where it was in front is only for an app that says nothing.
#[test]
fn what_the_app_says_from_behind_comes_first() {
    let desk = mum(DELETE, Level::Ask);
    desk.fake.world().apps[0].mum = None;
    let moves = || {
        let mut world = desk.fake.world();
        let lent = world.is_lent();
        match world.asked.len() {
            2 if lent => world.apps[0].focus = Some(Id(PUBLISH)),
            2 => world.apps[0].focus = Some(Id(NOTE)),
            _ => {}
        }
        false
    };
    let steps = serde_json::json!([{"do": "front"}, {"do": "press", "target": "space"}]);
    let out = desk.engine.act(&engine::Call { cancelled: &moves, ..desk.call() }, "Notes", &steps);
    let asked = asked(&desk);
    assert!(asked.len() == 1 && asked[0].contains("Delete account"), "{asked:?}");
    assert!(landed(&desk) == [Some(Id(NOTE))] && desk.record().is_empty(), "{}", out.text);
}

/// The page went nowhere: it is the cursor that is somewhere else, or that can't be told.
#[test]
fn a_cursor_off_the_page_is_said_to_be_that() {
    for cursor in [Id(9_999), Id(1003)] {
        let widgets = vec![
            w(Role::Window, "Shop"),
            w(Role::Page, "Shop").at("https://example.com/"),
            w(Role::Row, "Offer"),
            w(Role::Row, "German").at("https://example.com/"),
        ];
        let mut app = FakeApp::new(1, "App", widgets);
        // It stands in a frame.
        let around = app.widgets[1].control.place.clone();
        app.widgets[2].control.place = Place::page("https://example.net/", Some(&around));
        app.app.kind = Kind::Browser;
        (app.focus, app.mum) = (Some(cursor), Some(0));
        let mut desk = Desk::new(vec![app]);
        desk.caller = common::known(Caller::at(Level::Full));
        desk.person.yes.store(true, Ordering::SeqCst);
        let out = desk.does(&[("click", "German", ""), ("press", "down", "")]);
        assert!(
            out.failed
                && out.text.contains("The cursor is on another website, or it can't be told")
                && landed(&desk).is_empty(),
            "{}",
            out.text
        );
        assert!(!out.text.contains("The page went"), "{}", out.text);
    }
}

/// The page stays where it is, and the cursor goes from its field to the browser's own or back, at any moment of the step.
#[test]
fn a_cursor_that_leaves_the_page_or_comes_back_is_no_other_website() {
    let (own, field) = (Id(1002), Id(1004));
    // A browser can fail to say which page it draws while the list under its address field opens.
    for (from, to, untold) in [(own, field, false), (field, own, false), (field, own, true)] {
        for key in ["x", "return", "ctrl+a"] {
            let mut told = 0;
            for nth in 0..40 {
                let page = "https://example.com/";
                let widgets = vec![
                    w(Role::Window, "Shop"),
                    w(Role::Field, "Address and search bar"),
                    w(Role::Page, "Shop").at(page),
                    w(Role::Field, "Name").at(page),
                ];
                let mut app = FakeApp::new(1, "App", widgets);
                (app.app.kind, app.focus) = (Kind::Browser, Some(from));
                let mut desk = Desk::new(vec![app]);
                desk.caller = common::known(Caller::at(Level::Full));
                desk.person.yes.store(true, Ordering::SeqCst);
                desk.fake.world().front = Some(1);
                let calls = std::cell::Cell::new(0);
                let moves = || {
                    calls.set(calls.get() + 1);
                    if calls.get() > nth {
                        let mut world = desk.fake.world();
                        world.apps[0].focus = Some(to);
                        world.apps[0].widgets[2..].iter_mut().for_each(|w| w.hidden = untold);
                    }
                    false
                };
                let steps = serde_json::json!([{"do": "press", "target": key}]);
                let out = desk.engine.act(&engine::Call { cancelled: &moves, ..desk.call() }, "App", &steps);
                assert!(!out.text.contains("another website"), "{from:?} {key} {nth}: {}", out.text);
                let moved = out.text.contains("The cursor moved meanwhile, so this wasn't done.");
                assert!(!moved || out.failed && landed(&desk).is_empty(), "{key} {nth}: {}", out.text);
                told += usize::from(moved);
            }
            // The other rounds went on with the cursor where it was then, or were over before it moved.
            assert!(
                told > 0 || key != if untold { "x" } else { "return" } || !untold && from == field,
                "it was never said"
            );
        }
    }
}

/// Whichever of the two is said then, no key goes that was judged for the other one.
#[test]
fn a_cursor_that_leaves_with_its_page_is_refused_too() {
    let (own, field) = (Id(1002), Id(1004));
    for (from, to) in [(own, field), (field, own)] {
        let mut refused = 0;
        for nth in 0..40 {
            let shows = |page: &str| {
                vec![
                    w(Role::Window, "Shop"),
                    w(Role::Field, "Address and search bar"),
                    w(Role::Page, "Shop").at(page),
                    w(Role::Field, "Name").at(page),
                ]
            };
            let mut app = FakeApp::new(1, "App", shows("https://example.com/"));
            (app.app.kind, app.focus) = (Kind::Browser, Some(from));
            let mut desk = Desk::new(vec![app]);
            desk.caller = common::known(Caller::at(Level::Full));
            desk.person.yes.store(true, Ordering::SeqCst);
            desk.fake.world().front = Some(1);
            let calls = std::cell::Cell::new(0);
            let moves = || {
                calls.set(calls.get() + 1);
                if calls.get() == nth + 1 {
                    let mut world = desk.fake.world();
                    let other = FakeApp::new(1, "App", shows("https://example.org/")).widgets;
                    (world.apps[0].widgets, world.apps[0].focus) = (other, Some(to));
                }
                false
            };
            let steps = serde_json::json!([{"do": "press", "target": "x"}]);
            let out = desk.engine.act(&engine::Call { cancelled: &moves, ..desk.call() }, "App", &steps);
            let went = landed(&desk);
            assert!(went.is_empty() || went == [Some(from)] || went == [Some(to)], "{went:?}");
            assert!(!out.failed || went.is_empty(), "{nth}: {}", out.text);
            refused += usize::from(out.failed);
        }
        assert!(refused > 0, "it never came in between");
    }
}

/// A key and a menu item are no control's name: one called like them that shows only in front changes nothing.
#[test]
fn a_control_called_like_the_key_changes_nothing() {
    for (does, what, label) in
        [("press", "a", "A"), ("press", "space", "Space"), ("menu", "Edit > Paste", "Edit > Paste")]
    {
        let desk = mum(NOTE, Level::Full);
        {
            let mut world = desk.fake.world();
            let app = &mut world.apps[0];
            let mut twin = w(Role::Button, label).hidden();
            twin.control.id = app.id(11);
            app.widgets.push(twin);
            world.coming = vec![Does::Show(11, true)];
        }
        let out = desk.does(&[(does, what, "")]);
        assert!(!out.failed && out.borrowed.len() == 1, "{what}: {}", out.text);
    }
}
