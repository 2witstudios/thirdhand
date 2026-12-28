//! Every key and click that could open what is in a browser's window for files, where the platform says nothing of that
//! window: it is asked about as giving a file, also for whoever may do what is unclear.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, allows};
use engine::rules::{Rule, What, Where};
use hands::fake::{Does, FakeApp, Opens, Widget, w};
use hands::{Id, Kind, Place, Role};

const FIELD: Option<Id> = Some(Id(1004));
const ROW: Option<Id> = Some(Id(1005));
const OPEN: Option<Id> = Some(Id(1006));
const UNSEEN: Option<Id> = Some(Id(9999));

fn desk(focus: Option<Id>, default: Option<Id>) -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let opened = || vec![Does::Record("opened".into())];
    let mut page = deep(w(Role::Page, "Shop"), 1);
    page.control.place = Place::page("https://example.com/", None);
    let all = vec![
        deep(w(Role::Window, "Shop"), 0),
        page,
        deep(w(Role::Dialog, "Open"), 1),
        deep(w(Role::Combo, "File name:"), 2).holds("C:\\made-up\\papers\\taxes.pdf"),
        deep(w(Role::Row, "notes.txt"), 3).does(opened()),
        deep(w(Role::Button, "Open"), 2).does(opened()),
        deep(w(Role::Button, "Cancel"), 2),
    ];
    let mut app = FakeApp::new(1, "Browser", all);
    app.app.kind = Kind::Browser;
    (app.focus, app.default) = (focus, default);
    let mut desk = Desk::new(vec![app]);
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk.caller.layers[0]
        .rules
        .push(Rule { place: None, ..allows("unclear", Some(What::Unclear), Where::AnyApp) });
    desk
}

#[test]
fn no_key_and_no_click_opens_it_unasked() {
    let mut wrong = Vec::new();
    for focus in [None, FIELD, ROW, OPEN, UNSEEN] {
        for default in [None, OPEN, UNSEEN] {
            for (verb, target) in [
                ("press", "return"),
                ("press", "space"),
                ("press", "alt+o"),
                ("press", "ctrl+o"),
                ("press", "cmd+o"),
                ("press", "ctrl+return"),
                ("open", "notes.txt"),
                ("click", "Open"),
            ] {
                let desk = desk(focus, default);
                let out = desk.does(&[(verb, target, "")]);
                let asked = desk.person.asked.lock().unwrap();
                let told = asked.iter().any(|q| q.risk.to_string() == "hands a file to a website");
                // A space goes into the field, and what is refused opens nothing.
                let writes = target == "space" && focus == FIELD;
                if !(told || writes || out.failed && asked.is_empty()) || !desk.record().is_empty() {
                    wrong.push(format!("{verb} {target}, cursor {focus:?}, default {default:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} unasked:\n{}", wrong.len(), wrong.join("\n"));
}

/// A button can work only once its app was in front with the file chosen, and a moment later. `sees` is when, counted
/// from when the app was asked to come.
fn sees(after: u64) -> Desk {
    let desk = desk(FIELD, OPEN);
    let path = "C:\\made-up\\papers\\taxes.pdf".to_owned();
    let page = Some(Place::page("https://example.com/", None));
    let opens =
        Opens { by: (4, 6), disk: vec![(path.clone(), path)], page, sees: Some(after), ..Opens::default() };
    desk.fake.world().apps[0].opens = Some(opens);
    desk.person.yes.store(true, std::sync::atomic::Ordering::Relaxed);
    desk
}

#[test]
fn a_button_that_has_to_see_the_file_in_front_gets_the_front_once() {
    // Before the front is back, a moment after, and as late as it is waited for.
    for after in [20, 400, 900] {
        let desk = sees(after);
        let out = desk.does(&[("click", "Open", "")]);
        assert_eq!(desk.record(), ["opened"], "{after} ms: {}", out.text);
        assert_eq!((desk.person.asked.lock().unwrap().len(), out.borrowed.len()), (1, 1), "{after} ms");
    }
    let desk = sees(60_000);
    let out = desk.does(&[("click", "Open", "")]);
    assert!(out.text.contains("It stayed disabled, even with the app in front."), "{}", out.text);
    assert_eq!((desk.record().len(), out.borrowed.len()), (0, 1), "{}", out.text);
}
