//! Keys that put in text or take some out go only where it is known what has the cursor, whatever the menu calls them.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::Desk;
use common::odd::Odd;
use engine::guard::{Guard, Permit, Verdict};
use engine::receipt::Receipt;
use engine::risk::Risk;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::{Engine, Limits};
use hands::fake::{Does, Fake, FakeApp, Widget, w};
use hands::{Action, Chord, Hands, Id, Kind, Moment, Role, Scope, Site, Trouble};

const WINDOW: Option<Id> = Some(Id(1001));
const NOTE: Option<Id> = Some(Id(1002));
const PASSWORD: Option<Id> = Some(Id(1003));
/// A button that does nothing.
const NOTHING: Option<Id> = Some(Id(1004));
const HIDDEN: Option<Id> = Some(Id(9_999));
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
    app_with(cursor, says, vec![])
}

fn app_with(cursor: Option<Id>, says: Option<u64>, more: Vec<Widget>) -> FakeApp {
    let mut widgets = vec![
        w(Role::Window, "Notes"),
        w(Role::Field, "Note").holds("abc"),
        w(Role::Field, "Password").secret().holds("abc"),
    ];
    widgets.extend(more);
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

fn rule(answer: Answer, what: Option<What>, place: Option<Where>) -> Rule {
    let id = "theirs".into();
    Rule { id, answer, what, place, control: None, exactly: None, until: None, times: None }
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
                    assert!(
                        out.text.contains(
                            "Click the control first, or use a menu item. If the window shows no control"
                        ),
                        "{what}"
                    );
                    assert!(out.borrowed.len() <= 1, "{what}");
                    assert_eq!(desk.fake.world().apps[0].widgets[1].knows.value, "abc", "{what}");
                }
            }
        }
    }
}

/// An app that has come forward by itself doesn't need the front any more, but nobody has said yet where the key goes.
#[test]
fn an_app_that_is_there_already_is_asked_all_the_same() {
    for key in TEXT {
        for (cursor, says, goes) in [(NOTE, Some(15), true), (NOTE, Some(1_000), false), (None, None, false)]
        {
            let desk = desk(app(cursor, says), Level::Full);
            desk.fake.world().front = Some(1);
            let out = desk.does(&[("press", key, "")]);
            assert_eq!(done(&desk), usize::from(goes), "{key} {cursor:?} {says:?}: {}", out.text);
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

/// Return may send something that nobody sees, whatever the window is called and whichever button it has. Keys that put no
/// text anywhere go on, but for one that saves: the agent has used nothing there.
#[test]
fn return_is_asked_about_where_nobody_says_what_has_the_cursor() {
    for (key, asks) in [("return", 1), ("escape", 0), ("cmd+s", 1), ("down", 0)] {
        for (cursor, default) in [(WINDOW, None), (WINDOW, NOTHING), (None, None), (None, NOTHING)] {
            let mut app = app_with(cursor, None, vec![w(Role::Button, "Copy")]);
            app.default = default;
            let desk = desk(app, Level::Ask);
            let out = desk.does(&[("press", key, "")]);
            let what = format!("{key} {cursor:?} {default:?}: {}", out.text);
            assert_eq!(desk.person.asked.lock().unwrap().len(), asks, "{what}");
            assert!(!out.failed && done(&desk) == 1, "{what}");
        }
    }
}

/// In a messenger that is sending, and a yes to what isn't clear is none to that.
#[test]
fn return_in_a_messenger_that_says_nothing_is_sending() {
    for (cursor, default) in
        [(WINDOW, None), (WINDOW, NOTHING), (None, None), (None, NOTHING), (HIDDEN, None)]
    {
        let mut app = app_with(cursor, None, vec![w(Role::Button, "Copy")]);
        app.app.kind = Kind::Messenger;
        app.default = default;
        let mut desk = desk(app, Level::Ask);
        desk.caller.layers[0].rules.push(rule(Answer::Allow, Some(What::Unclear), None));
        let out = desk.does(&[("press", "return", "")]);
        let asked = desk.person.asked.lock().unwrap();
        assert!(
            asked.len() == 1 && asked[0].risk == Risk::Send,
            "{cursor:?} {default:?}: {asked:?} {}",
            out.text
        );
    }
}

/// A double click on such a button is a click on it.
#[test]
fn a_button_that_pastes_does_so_nowhere_unseen() {
    let late = Some(15);
    for (cursor, says, goes) in [
        (NOTE, None, true),
        (NOTE, late, true),
        (WINDOW, None, false),
        (HIDDEN, None, false),
        (None, None, false),
    ] {
        for verb in ["click", "open"] {
            // A double click isn't held up until the app says something. Known, and still to do.
            if verb == "open" && (cursor, says) == (None, None) {
                continue;
            }
            let app = app_with(
                cursor,
                says,
                vec![w(Role::Button, "Paste").does(vec![Does::Record("done".into())])],
            );
            let desk = desk(app, Level::Full);
            let out = desk.does(&[(verb, "Paste", "")]);
            assert_eq!(!desk.record().is_empty(), goes, "{verb} {cursor:?} {says:?}: {}", out.text);
        }
    }
}

/// Nor does Return paste where nobody sees what has the cursor, by a button that does.
#[test]
fn return_pastes_nowhere_unseen() {
    for level in [Level::Full, Level::Ask] {
        for cursor in [WINDOW, HIDDEN, None] {
            let mut app = app_with(cursor, None, vec![w(Role::Button, "Paste")]);
            app.default = NOTHING;
            let desk = desk(app, level);
            let out = desk.does(&[("press", "return", "")]);
            let refused = matches!(out.receipts[0], Receipt::Refused(_));
            assert!(refused && done(&desk) == 0, "{cursor:?} {level:?}: {}", out.text);
        }
    }
}

/// F5 and the like put in no text. What they do isn't known.
#[test]
fn a_function_key_goes_on() {
    for cursor in [None, WINDOW, PASSWORD, Some(Id(1004)), Some(Id(1005))] {
        for (level, asks) in [(Level::Full, 0), (Level::Ask, 1)] {
            let more = vec![w(Role::Image, "Screen"), w(Role::Page, "Help").at("https://example.com/")];
            let desk = desk(app_with(cursor, None, more), level);
            let out = desk.does(&[("press", "f5", "")]);
            // Being on the website is asked by itself.
            let asked = desk.person.asked.lock().unwrap().iter().filter(|q| q.risk != Risk::Go).count();
            assert!(!out.failed && done(&desk) == 1, "{cursor:?}: {}", out.text);
            assert_eq!(asked, asks, "{cursor:?} {level:?}: {}", out.text);
        }
    }
}

/// A window that is all an app names says nothing of whose page is in it.
#[test]
fn a_rule_for_a_website_holds_where_only_the_window_is_named() {
    let site = Where::Site(Site::Host("example.com".into()));
    let frame = Some(Id(1004));
    for (cursor, says) in [(WINDOW, None), (WINDOW, Some(0)), (frame, None), (frame, Some(0)), (None, None)] {
        for step in
            [("press", "return", ""), ("press", "down", ""), ("press", "f5", ""), ("menu", "Edit > Undo", "")]
        {
            let undo = vec![Does::Record("undone".into())];
            let shop = w(Role::Page, "Shop").at("https://example.com/");
            let app = app_with(cursor, says, vec![w(Role::Group, "Frame"), shop]);
            let app = app.item("Edit > Undo", "", undo, false);
            let mut desk = desk(app, Level::Full);
            desk.caller.layers[0].rules.push(rule(Answer::Never, None, Some(site.clone())));
            let out = desk.does(&[step]);
            assert!(matches!(out.receipts[0], Receipt::Refused(_)), "{cursor:?} {step:?}: {}", out.text);
            assert_eq!(done(&desk), 0, "{cursor:?} {step:?}: {}", out.text);
        }
    }
}

/// Whatever has the cursor there, and whoever would allow it.
#[test]
fn nothing_is_put_into_a_password_or_taken_out() {
    for level in [Level::Full, Level::Ask] {
        for key in TEXT {
            let desk = desk(app(PASSWORD, None), level);
            let out = desk.does(&[("press", key, "")]);
            assert!(
                matches!(out.receipts[0], Receipt::Refused(_)) && done(&desk) == 0,
                "{key}: {}",
                out.text
            );
        }
    }
}

/// A platform can know that no key may go to that window at all. Then the front isn't taken only to be told so.
#[test]
fn no_front_is_taken_for_a_key_that_the_platform_refuses() {
    for key in TEXT {
        let mut desk = desk(app(NOTE, Some(0)), Level::Full);
        let act = Box::new(|fake: &Fake, permit: Permit, until| match permit.action() {
            Action::Keys(..) => Err(Trouble::Cannot("The person was in that window last.")),
            _ => fake.act(permit, until),
        });
        desk.engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
        let out = desk.does(&[("press", key, "")]);
        assert!(out.failed && out.text.contains("was in that window last"), "{key}: {}", out.text);
        assert!(out.borrowed.is_empty(), "{key}: {:?}", out.borrowed);
    }
}

/// An option of a button that opens a list is a menu item to whoever reads it.
#[test]
fn an_option_that_pastes_does_so_nowhere_unseen_nor_into_a_password() {
    let late = Some(15);
    let rows = [(NOTE, None, true), (NOTE, late, true), (PASSWORD, None, false), (PASSWORD, late, false)];
    let unseen = [(WINDOW, None, false), (HIDDEN, None, false), (None, None, false)];
    let mut wrong = Vec::new();
    for (cursor, says, goes) in rows.into_iter().chain(unseen) {
        for step in [("choose", "More", "Paste"), ("click", "More", "")] {
            let more = w(Role::MenuButton, "More").offers(&["Copy", "Paste"]);
            let desk = desk(app_with(cursor, says, vec![more]), Level::Full);
            let steps = if step.0 == "click" { vec![step, ("click", "Paste", "")] } else { vec![step] };
            let out = desk.does(&steps);
            let world = desk.fake.world();
            let picked = |a: &Action| {
                matches!(a, Action::Pick { .. }) || matches!(a, Action::Press(c) if c.label == "Paste")
            };
            if world.journal.iter().any(|e| picked(&e.action)) != goes {
                wrong.push(format!("{cursor:?} {says:?} {step:?}: {}", out.text));
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {}", wrong.len(), wrong.join("\n"));
}

/// The platform is asked with leave like this, and says itself that the key needs the front.
#[test]
fn a_text_key_gets_leave_before_anyone_said_what_has_the_cursor() {
    let desk = desk(app(None, None), Level::Full);
    let it = desk.fake.find("Notes").unwrap();
    let mut view = desk.fake.read(&it, Scope::Visible, Moment(Duration::MAX)).unwrap();
    view.focus = None;
    for key in TEXT {
        let action = Action::Keys(Chord::parse(key).unwrap(), None);
        let table = common::table(&Caller::at(Level::Full));
        let said = Guard::default().judge(&table, common::case(it.clone(), action, &view), None);
        assert!(matches!(said, Verdict::Go(_)), "{key}: {said:?}");
    }
}
