//! A key of ours that may have gone to a window which came in front just then is told, in its own step. And what closes a
//! window or a tab is asked about, in whichever menu it stands.
#![allow(clippy::unwrap_used)]

mod common;

use common::Desk;
use engine::rules::{Caller, Level};
use hands::fake::{Does, FakeApp, w};
use hands::{Kind, Role, What};

const ASTRAY: &str = "Another window came in front just as the key went, and may have got it. Look at what it did there, and tell the person.";

fn desk(kind: Kind, level: Level, item: &str, keys: &str, does: Vec<Does>) -> Desk {
    let widgets = vec![w(Role::Window, "Notes"), w(Role::Area, "Text")];
    let mut app = FakeApp::new(1, "Notes", widgets).item(item, keys, does, false);
    app.app.kind = kind;
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::known(Caller::at(level));
    desk
}

/// It stops nothing: what comes next is judged by the window as it is.
#[test]
fn a_key_that_may_have_gone_elsewhere_is_told_in_its_step() {
    let heard = vec![Does::Heard(What::KeyAstray), Does::Record("saved".into())];
    let desk = desk(Kind::Ordinary, Level::Full, "File > Save", "cmd+s", heard);
    let text = desk.does(&[("wait", "Notes", ""), ("press", "cmd+s", ""), ("type", "Text", "Ana")]).text;
    let line = |n: usize| text.lines().find(|l| l.starts_with(&format!("{n}. "))).unwrap();
    assert!(line(2).contains(ASTRAY) && text.matches(ASTRAY).count() == 1, "{text}");
    assert!(line(3).starts_with("3. confirmed"), "{text}");
    // It is told once, and not again by the next answer.
    assert!(!desk.does(&[("wait", "Notes", "")]).text.contains(ASTRAY));
}

#[test]
fn what_closes_a_window_is_asked_about() {
    for item in [
        "File > Close",
        "File > Close Window",
        "Window > Close Window",
        "File > Close Tab",
        "Window > Close All",
        "Window > Close all windows",
    ] {
        for (kind, level) in
            [(Kind::Ordinary, Level::Ask), (Kind::Browser, Level::Ask), (Kind::Ordinary, Level::Full)]
        {
            for step in [("menu", item, ""), ("press", "cmd+w", "")] {
                let desk = desk(kind, level, item, "cmd+w", vec![Does::Record("closed".into())]);
                let text = desk.does(&[step]).text;
                let asks = usize::from(level == Level::Ask);
                assert_eq!(
                    desk.person.asked.lock().unwrap().len(),
                    asks,
                    "{item} {kind:?} {level:?}: {text}"
                );
                assert_eq!(desk.record().len(), 1 - asks, "{text}");
            }
        }
    }
}

/// The menu it stands in asks nobody for what only shows something.
#[test]
fn the_rest_of_such_a_menu_goes_unasked() {
    let desk = desk(Kind::Ordinary, Level::Ask, "Window > Zoom", "", vec![Does::Record("zoomed".into())]);
    let text = desk.does(&[("menu", "Window > Zoom", "")]).text;
    assert!(desk.person.asked.lock().unwrap().is_empty() && desk.record() == ["zoomed"], "{text}");
}
