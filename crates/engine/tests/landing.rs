//! A key landed where it was meant to if the field then shows just what it gives there, and no other key can have done it.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::Desk;
use engine::chord::Chord;
use engine::hands::Ticket;
use engine::landing::{Field, Unseen};
use hands::fake::{Does, FakeApp, Manner, Twist, w};
use hands::{Role, What};

fn key(key: &str) -> Chord {
    Chord::parse(key).unwrap()
}

fn field(text: &str, from: usize, to: usize) -> Field {
    Field { text: text.into(), from, to, ends: 0 }
}

#[test]
fn a_key_gives_just_that_text() {
    for (text, from, to, pressed, gives) in [
        ("Ann", 3, 3, "z", "Annz"),
        ("Ann", 1, 2, "z", "Azn"),
        ("Ann", 3, 3, "shift+z", "AnnZ"),
        ("Zoë", 3, 3, "é", "Zoëé"),
        ("Ann", 0, 0, "space", " Ann"),
        ("Ann", 3, 3, "backspace", "An"),
        ("Ann", 1, 3, "backspace", "A"),
        ("Ann", 1, 3, "delete", "A"),
        ("Ann", 0, 0, "delete", "nn"),
    ] {
        assert_eq!(field(text, from, to).after(&key(pressed)), [gives], "{pressed} in {text}");
    }
}

/// That it shows the same as before would say nothing.
#[test]
fn what_changes_nothing_or_cannot_be_foretold_has_no_text() {
    for (from, to, pressed) in [
        (0, 0, "backspace"),
        (3, 3, "delete"),
        (1, 2, "n"),
        (3, 3, "cmd+v"),
        (3, 3, "ctrl+alt+q"),
        (3, 3, "shift+1"),
        // A German keyboard gives "?" here, and no letter's own capital says so.
        (3, 3, "shift+ß"),
        (3, 3, "shift+ı"),
        (3, 3, "shift+é"),
        (3, 3, "left"),
        (3, 3, "f5"),
        (3, 3, "return"),
        (9, 9, "z"),
        (3, 9, "z"),
    ] {
        assert!(field("Ann", from, to).after(&key(pressed)).is_empty(), "{pressed} at {from}");
    }
}

#[test]
fn a_cursor_that_can_be_at_either_side_of_a_line_break_gives_either_text() {
    let area = Field { ends: 1, ..field("An\n", 2, 2) };
    assert_eq!(area.after(&key("z")), ["Anz\n", "An\nz"]);
    assert_eq!(area.after(&key("backspace")), ["A\n", "An"]);
}

/// Whether the second key can still be seen to land if the first never was.
fn seen_after(first: &str, second: &str) -> bool {
    let mut page = Unseen::default();
    page.goes(&key(first));
    page.goes(&key(second));
    page.landed(&key(second), 0)
}

#[test]
fn a_key_that_is_still_on_its_way_never_passes_for_another() {
    for (first, second) in [
        ("n", "n"),
        // With capitals locked.
        ("n", "shift+n"),
        ("shift+n", "n"),
        ("space", "space"),
        ("return", "return"),
        ("backspace", "delete"),
        ("delete", "backspace"),
        ("n", "backspace"),
        // What these give is up to the keyboard.
        ("shift+1", "!"),
        ("shift+é", "2"),
        // Some keyboards lock more than letters.
        ("é", "2"),
        ("1", "2"),
        ("ctrl+alt+q", "@"),
    ] {
        assert!(!seen_after(first, second), "{first}, then {second}");
    }
    let others = [("n", "a"), ("shift+1", "a"), ("ctrl+alt+q", "a"), ("left", "backspace"), ("space", "n")];
    for (first, second) in others.into_iter().chain([("cmd+n", "n"), ("backspace", "n"), ("1", "a")]) {
        assert!(seen_after(first, second), "{first}, then {second}");
    }
}

/// A page can select something else before the late key comes.
#[test]
fn a_shorter_text_can_be_the_doing_of_any_late_key() {
    let gives = |text, from, to, pressed: &str| field(text, from, to).after(&key(pressed));
    assert_eq!(gives("aab", 0, 2, "a"), gives("aab", 1, 1, "backspace"));
    assert_eq!(gives("abb", 0, 2, "a"), gives("abb", 1, 3, "b"));
    assert_eq!(gives("ba", 0, 0, "delete"), gives("ba", 0, 2, "a"));
    // Return over both characters of "x⏎" leaves the same.
    assert_eq!(gives("x\n", 1, 1, "backspace"), ["\n"]);
    for (first, second, replaced, seen) in [
        ("backspace", "a", 2, false),
        ("delete", "a", 2, false),
        ("b", "a", 2, false),
        ("space", "a", 2, false),
        ("return", "a", 2, true),
        ("return", "delete", 0, true),
        ("tab", "delete", 0, true),
        ("ctrl+v", "delete", 0, true),
        ("ctrl+shift+v", "delete", 0, true),
        // A letter, one more character of some keyboards, and a cut, which always leaves what a deletion leaves.
        ("v", "delete", 0, false),
        ("shift+v", "delete", 0, false),
        ("ctrl+alt+v", "delete", 0, false),
        ("ctrl+x", "delete", 0, false),
        ("a", "delete", 0, false),
        ("a", "backspace", 3, false),
        // One for one, or one more, only that key gives.
        ("backspace", "a", 1, true),
        ("b", "a", 1, true),
        ("b", "a", 0, true),
        ("return", "a", 1, true),
        // These put nothing in and take nothing out.
        ("left", "a", 2, true),
        ("cmd+n", "delete", 0, true),
    ] {
        let mut page = Unseen::default();
        page.goes(&key(first));
        page.goes(&key(second));
        assert_eq!(page.landed(&key(second), replaced), seen, "{first}, then {second} over {replaced}");
    }
}

#[test]
fn only_its_own_sign_ends_it_and_each_key_counts() {
    let (mut page, n) = (Unseen::default(), key("n"));
    for _ in 0..3 {
        page.goes(&n);
        assert!(page.landed(&n, 0), "each was seen before the next one went");
    }
    page.goes(&n);
    // The next one went before that was seen: what shows then can be either's, so neither is told, nor any later.
    for _ in 0..3 {
        page.goes(&n);
        assert!(!page.landed(&n, 0));
    }
    page.goes(&key("a"));
    assert!(page.landed(&key("a"), 0));
    assert!(!Unseen::default().landed(&n, 0), "it never went");
}

const HERE: &str = "The field it was meant for changed just as this key changes it.";
const PASSWORD: &str = "This key may have gone into a password field. Stop typing here and tell the person.";

/// The receipts of a letter and a step after it, if this is said of the letter so long after the start.
fn typed(said: &[(u64, What)]) -> String {
    let widgets = vec![w(Role::Window, "Notes"), w(Role::Area, "Text")];
    let mut app = FakeApp::new(1, "Notes", widgets);
    app.manner = Manner::Promised;
    let desk = Desk::new(vec![app]);
    {
        let mut world = desk.fake.world();
        world.front = Some(1);
        world.twists.insert(1, Twist::Mute);
        world.apps[0].focus = Some(hands::Id(1002));
        for (ms, what) in said {
            world.by_itself(1, Duration::from_millis(*ms), Does::Heard(*what));
        }
    }
    desk.does(&[("press", "x", ""), ("type", "Text", "Ana")]).text
}

#[test]
fn the_receipt_says_what_was_seen_of_the_key() {
    let (its, other) = (Ticket(0), Ticket(77));
    let silent = typed(&[]);
    assert!(silent.contains("1. SENT") && silent.contains("2. confirmed"), "{silent}");
    assert_eq!(typed(&[(300, What::Landed(other)), (300, What::InPassword(other))]), silent);
    let here = typed(&[(300, What::Landed(its))]);
    assert!(here.contains("1. confirmed") && here.contains(HERE) && here.contains("2. confirmed"), "{here}");
    let password = [(300, What::Landed(its)), (300, What::InPassword(its))];
    for said in [&password[..], &password[1..]] {
        let text = typed(said);
        assert!(text.contains("1. SENT") && text.contains(PASSWORD) && !text.contains(HERE), "{text}");
        assert!(!text.contains("2. confirmed"), "{text}");
    }
}

/// The answer to this key in the first field of a page, if the cursor is there right after it, and the first field gone so many ms later.
fn beside(key: &str, cursor: u64, gone: Option<u64>) -> String {
    let page = "https://example.com/";
    let widgets = vec![
        w(Role::Window, "Shop"),
        w(Role::Page, "Shop").at(page),
        w(Role::Field, "First").at(page),
        w(Role::Field, "Card number").at(page),
        w(Role::Field, "Password").at(page).secret(),
        w(Role::Button, "Help").at(page),
        w(Role::Field, "Address and search bar"),
        w(Role::Field, "Balance"),
    ];
    let mut app = FakeApp::new(1, "Shop", widgets);
    (app.app.kind, app.focus) = (hands::Kind::Browser, Some(hands::Id(1003)));
    let around = app.widgets[1].control.place.clone();
    app.widgets[7].control.place = hands::Place::page("https://example.net/", Some(&around));
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::known(engine::rules::Caller::at(engine::rules::Level::Ask));
    desk.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
    desk.fake.world().front = Some(1);
    let moves = || {
        let mut world = desk.fake.world();
        if !world.journal.is_empty() {
            world.apps[0].focus = Some(hands::Id(cursor));
            match gone {
                Some(0) => world.apps[0].widgets[2] = w(Role::Field, "First").at(page).hidden(),
                Some(ms) => world.by_itself(1, Duration::from_millis(ms), Does::Show(3, false)),
                None => {}
            }
        }
        false
    };
    let steps = serde_json::json!([{"do": "press", "target": key}]);
    desk.engine.act(&engine::Call { cancelled: &moves, ..desk.call() }, "Shop", &steps).text
}

#[test]
fn a_cursor_in_another_field_after_the_key_is_told() {
    const FORM: &str = "and can have sent its form.";
    for (key, cursor, name) in
        [("return", 1004, "Card number"), ("x", 1004, "Card number"), ("return", 1005, "Password")]
    {
        let text = beside(key, cursor, None);
        let says =
            format!("The cursor is in another field after it, \"{name}\". The key may have gone there");
        assert!(text.contains("1. SENT") && text.contains(&says), "{key}: {text}");
        assert_eq!(text.contains(FORM), key == "return", "{key}: {text}");
    }
    let own = beside("return", 1007, None);
    assert!(own.contains(FORM), "{own}");
    // In a frame of another website that the agent hasn't been let into: that there is one, and not its name.
    let frame = beside("return", 1008, None);
    assert!(frame.contains("another field after it. The key") && !frame.contains("Balance"), "{frame}");
    // Its own field, a button, and a key that neither types nor sends.
    for (key, cursor) in [("return", 1003), ("return", 1006), ("tab", 1004), ("right", 1004)] {
        assert!(!beside(key, cursor, None).contains("another field after it"), "{key} {cursor}");
    }
    let sent = beside("return", 1004, Some(1));
    assert!(sent.contains(FORM), "seen before the form was gone: {sent}");
    const GONE: &str = "so it can't be seen which one took it. It can have sent another form.";
    let new = beside("return", 1004, Some(0));
    assert!(
        !new.contains("another field") && new.contains(GONE),
        "a new page puts the cursor anywhere: {new}"
    );
    assert!(!beside("x", 1004, Some(0)).contains(GONE) && !beside("return", 1003, None).contains(GONE));
}

/// Return in the browser's own field brings a page that puts the cursor in its field, or the page that was there does.
#[test]
fn a_page_that_comes_by_the_address_may_have_the_cursor() {
    for (was_there, told) in [(true, true), (false, false)] {
        let page = "https://example.com/";
        let field = w(Role::Field, "Search").at(page);
        let widgets = vec![
            w(Role::Window, "Shop"),
            w(Role::Field, "Address and search bar"),
            w(Role::Page, "Shop").at(page),
            if was_there { field } else { field.hidden() },
        ];
        let mut app = FakeApp::new(1, "Shop", widgets);
        (app.app.kind, app.focus) = (hands::Kind::Browser, Some(hands::Id(1002)));
        let mut desk = Desk::new(vec![app]);
        desk.caller = common::known(engine::rules::Caller::at(engine::rules::Level::Ask));
        desk.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
        desk.fake.world().front = Some(1);
        let moves = || {
            let mut world = desk.fake.world();
            if !world.journal.is_empty() {
                world.apps[0].focus = Some(hands::Id(1004));
                world.apps[0].widgets[3].hidden = false;
            }
            false
        };
        let steps = serde_json::json!([{"do": "press", "target": "return"}]);
        let text = desk.engine.act(&engine::Call { cancelled: &moves, ..desk.call() }, "Shop", &steps).text;
        assert!(text.contains("1. ") && !text.contains("REFUSED"), "{text}");
        assert_eq!(text.contains("another field after it"), told, "there before: {was_there}: {text}");
    }
}

/// A look can have what a key wrote in another field, and the cursor as it was a moment before.
#[test]
fn a_cursor_that_is_read_too_soon_is_looked_for_once_more() {
    let page = "https://example.com/";
    let widgets = vec![
        w(Role::Window, "Shop"),
        w(Role::Page, "Shop").at(page),
        w(Role::Field, "First").at(page),
        w(Role::Field, "Second").at(page),
    ];
    let mut app = FakeApp::new(1, "Shop", widgets);
    (app.app.kind, app.focus, app.manner) = (hands::Kind::Browser, Some(hands::Id(1003)), Manner::Quiet);
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::known(engine::rules::Caller::at(engine::rules::Level::Full));
    desk.fake.world().front = Some(1);
    let since = std::cell::Cell::new(0);
    let moves = || {
        let mut world = desk.fake.world();
        if !world.journal.is_empty() {
            since.set(since.get() + 1);
            world.apps[0].widgets[3].control.value = "x".into();
            if since.get() > 1 {
                world.apps[0].focus = Some(hands::Id(1004));
            }
        }
        false
    };
    let steps = serde_json::json!([{"do": "press", "target": "x"}]);
    let text = desk.engine.act(&engine::Call { cancelled: &moves, ..desk.call() }, "Shop", &steps).text;
    assert!(text.contains("The cursor is in another field after it, \"Second\"."), "{} {text}", since.get());
}
