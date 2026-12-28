//! A key of ours that may have gone to a window which came in front just then is told. And what closes a
//! window or a tab is asked about, in whichever menu it stands.
#![allow(clippy::unwrap_used)]

mod common;

use common::Desk;
use engine::Call;
use engine::rules::{Caller, Level};
use hands::fake::{Does, FakeApp, w};
use hands::{Kind, Role, What};

const ASTRAY: &str = "Another window came in front just as a key was sent, and may have got it. Look at what it did there, and tell the person.";

fn desk(kind: Kind, level: Level, item: &str, keys: &str, does: Vec<Does>) -> Desk {
    let widgets = vec![w(Role::Window, "Notes"), w(Role::Area, "Text")];
    let mut app = FakeApp::new(1, "Notes", widgets).item(item, keys, does, false);
    app.app.kind = kind;
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::known(Caller::at(level));
    desk
}

/// It stops nothing: what comes next is judged by the window as it is. The last step's key is told by the same answer.
#[test]
fn a_key_that_may_have_gone_elsewhere_is_told_once() {
    let heard = vec![Does::Record("saved".into()), Does::Say(2, "Rent".into()), Does::Heard(What::KeyAstray)];
    for after in [&[][..], &[("type", "Text", "Ana")]] {
        let desk = desk(Kind::Ordinary, Level::Full, "File > Save", "cmd+s", heard.clone());
        // Nothing is lent for it, and the first look shows that it worked.
        desk.fake.world().front = Some(1);
        let out = desk.does(&[&[("press", "cmd+s", "")], after].concat());
        assert!(
            common::confirmed(&out) == 1 + after.len() && out.text.matches(ASTRAY).count() == 1,
            "{}",
            out.text
        );
        assert_eq!(desk.record(), ["saved"]);
        assert!(!desk.look("Notes").contains(ASTRAY));
    }
}

/// Where nobody reads the answer, the next one tells it.
#[test]
fn it_waits_for_an_answer_that_is_read() {
    let heard = vec![Does::Record("saved".into()), Does::Heard(What::KeyAstray)];
    let desk = desk(Kind::Ordinary, Level::Full, "File > Save", "cmd+s", heard);
    let gone = || !desk.record().is_empty();
    let steps = serde_json::json!([{"do": "press", "target": "cmd+s"}]);
    let text = desk.engine.act(&Call { cancelled: &gone, ..desk.call() }, "Notes", &steps).text;
    assert!(!text.contains(ASTRAY), "{text}");
    assert!(desk.look("Notes").contains(ASTRAY));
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
        "Window > Close Others",
        "Fenster > Schließen",
        "View > Tab schließen",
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
    for item in ["Window > Zoom", "Edit > Undo Close Tab"] {
        let desk = desk(Kind::Ordinary, Level::Ask, item, "", vec![Does::Record("done".into())]);
        let text = desk.does(&[("menu", item, "")]).text;
        assert!(desk.person.asked.lock().unwrap().is_empty() && desk.record() == ["done"], "{text}");
    }
}
