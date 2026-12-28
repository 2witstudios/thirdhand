//! Apps that are slow to answer, above all the first time they are read.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::cell::Cell;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::{Desk, confirmed};
use engine::{Call, Outcome};
use hands::fake::{Does, FakeApp, apps, w};
use hands::{Hands, Moment, Role};

/// An app that answers nothing for so long.
fn slow(ms: u64) -> Desk {
    let widgets = vec![
        w(Role::Window, "Notes"),
        w(Role::Button, "Bold").does(vec![Does::Record("bold".into())]),
        w(Role::Text, "").holds("100%"),
    ];
    let app = FakeApp::new(1, "Notes", widgets);
    let desk = Desk::new(vec![app.item(
        "View > Zoom in",
        "",
        vec![Does::Say(3, "110%".into()), Does::Record("zoom".into())],
        false,
    )]);
    desk.person.yes.store(true, Ordering::SeqCst);
    hangs(&desk, ms);
    desk
}

fn hangs(desk: &Desk, ms: u64) {
    let until = desk.fake.now() + Duration::from_millis(ms);
    desk.fake.world().apps[0].hangs = until;
}

/// How long it took, by the desktop's own clock.
fn took(desk: &Desk, from: Moment) -> Duration {
    desk.fake.now().since(from)
}

fn look(desk: &Desk) -> Outcome {
    desk.engine.look(&desk.call(), Some("Notes"), None, None)
}

#[test]
fn a_slow_first_look_is_waited_for() {
    for ms in [0, 1_400, 1_600, 3_100, 4_500] {
        let desk = slow(ms);
        let from = desk.fake.now();
        let out = look(&desk);
        assert!(!out.failed && out.text.contains("Bold"), "{ms}: {}", out.text);
        // As soon as it answers, and no later.
        assert!(took(&desk, from) < Duration::from_millis(ms + 300), "{ms}: {:?}", took(&desk, from));
    }
}

#[test]
fn an_app_that_never_answers_is_given_up() {
    let desk = slow(600_000);
    let from = desk.fake.now();
    let out = look(&desk);
    assert!(out.failed && out.text.contains("doesn't answer"), "{}", out.text);
    let took = took(&desk, from);
    assert!(took >= Duration::from_secs(4) && took < Duration::from_secs(6), "{took:?}");
}

/// The window can be read, and then its menus come up slowly.
#[test]
fn a_slow_menu_is_waited_for_and_used_once() {
    let mut waited = 0;
    for n in 1..12 {
        let desk = slow(0);
        desk.fake.world().suffer(1, &hands::fake::Mischief::HungRead(n));
        let from = desk.fake.now();
        let out = desk.does(&[("menu", "View > Zoom in", "")]);
        waited += usize::from(took(&desk, from) > Duration::from_secs(1));
        assert!(!out.text.contains("couldn't be read"), "read {n}: {}", out.text);
        assert_eq!((confirmed(&out), desk.record()), (1, vec!["zoom".to_owned()]), "read {n}: {}", out.text);
    }
    assert!(waited > 3, "{waited}");
}

/// It may have done it all the same: whatever changes something is asked for once.
#[test]
fn nothing_is_done_twice() {
    struct Hangs<'a>(&'a Desk, Cell<bool>);
    let mut hung = 0;
    for at in 1..40 {
        let desk = slow(0);
        let hangs = Hangs(&desk, Cell::new(false));
        let looks = Cell::new(0);
        let cancelled = || {
            looks.set(looks.get() + 1);
            if looks.get() == at && !hangs.1.replace(true) {
                self::hangs(hangs.0, 2_000);
            }
            false
        };
        let call = Call { cancelled: &cancelled, ..desk.call() };
        let steps = serde_json::json!([{"do": "click", "target": "Bold"}]);
        let out = desk.engine.act(&call, "Notes", &steps);
        assert!(desk.record().len() <= 1 && desk.fake.world().acts <= 1, "{at}: {}", out.text);
        hung += usize::from(desk.fake.world().acts == 1 && desk.record().is_empty());
    }
    assert!(hung > 0, "it never hung as it was asked to do something");
}

#[test]
fn a_stop_ends_the_waiting() {
    let desk = slow(600_000);
    let from = desk.fake.now();
    let over = || took(&desk, from) > Duration::from_millis(1_000);
    let out = desk.engine.look(&Call { cancelled: &over, ..desk.call() }, Some("Notes"), None, None);
    assert_eq!(out.text, "Cancelled.");
    assert!(took(&desk, from) < Duration::from_millis(1_700), "{:?}", took(&desk, from));
}

/// Why a window can't be read is told in the platform's words, and isn't taken for an app that hangs.
#[test]
fn a_window_that_cannot_be_read_says_why() {
    let why = "thirdhand may not read windows yet.";
    let desk = Desk::new(vec![apps::form(1)]);
    desk.fake.world().blind = Some(why);
    let out = desk.engine.look(&desk.call(), Some("Form"), None, None);
    assert!(out.failed && out.text.contains(why) && !out.text.contains("doesn't answer"), "{}", out.text);
    let text = desk.does(&[("click", "Newsletter", "")]).text;
    assert!(text.contains(why) && !text.contains("doesn't answer"), "{text}");
}
