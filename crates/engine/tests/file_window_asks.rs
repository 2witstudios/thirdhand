//! What the person reads of a step in the system's window for files, where it can't be told which file the website gets: the step,
//! the website and what is chosen there, and nothing else that the window or the page behind it shows.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::{Desk, SITE, allows};
use engine::risk::Risk;
use engine::rules::Where;
use hands::fake::{Does, FakeApp, Opens, Widget, w};
use hands::{Id, Kind, Place, Role, Tick};

const FIELD: u64 = 7;
const OPEN: u64 = 13;

/// A page with its own fields, and the window for files in front of it with this in its list.
fn desk(row: &str, page: Option<Place>) -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let of_page = |widget| {
        let mut widget = deep(widget, 1);
        widget.control.place = Place::page(&format!("https://{SITE}/"), None);
        widget
    };
    let mut password = of_page(w(Role::Field, "Password"));
    password.control.secure = true;
    let mut pane = deep(w(Role::Checkbox, "Preview pane"), 2);
    pane.control.tick = Some(Tick::Off);
    let mut chosen = deep(w(Role::Row, "way"), 3);
    chosen.control.selected = true;
    let mut app = FakeApp::new(
        1,
        "Browser",
        vec![
            deep(w(Role::Window, "Shop"), 0),
            of_page(w(Role::Page, "Shop")),
            of_page(w(Role::Field, "Remarks").holds("ring twice")),
            password,
            deep(w(Role::Dialog, "Open"), 1),
            deep(w(Role::Text, "4 items"), 2),
            deep(w(Role::Combo, "File name:"), 2).holds("old"),
            pane,
            deep(w(Role::Field, "Name").holds("real"), 3),
            deep(w(Role::Row, "proof.pdf"), 3),
            chosen,
            deep(w(Role::Row, row), 3).does(vec![Does::Record("opened".into())]),
            deep(w(Role::Button, "Open"), 2).does(vec![Does::Record("opened".into())]),
            deep(w(Role::Button, "Cancel"), 2),
        ],
    );
    app.app.kind = Kind::Browser;
    app.opens = Some(Opens { by: (FIELD, OPEN), disk: Vec::new(), page });
    (app.focus, app.default) = (Some(Id(1000 + FIELD)), Some(Id(1000 + OPEN)));
    let mut desk = Desk::new(vec![app]);
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk
}

/// The one question about this step. After a no nothing is opened.
fn asks(row: &str, page: Option<Place>, step: (&str, &str, &str)) -> String {
    let desk = desk(row, page);
    desk.person.yes.store(false, Ordering::SeqCst);
    let out = desk.does(&[step]);
    let asked = desk.person.asked.lock().unwrap().clone();
    assert!(asked.len() == 1 && out.failed && desk.record().is_empty(), "{step:?}: {asked:?} {}", out.text);
    assert!(asked[0].risk == Risk::Upload && asked[0].always.is_none(), "{step:?}: {asked:?}");
    asked[0].what.clone()
}

/// A system can hide what a file's name ends in, and a folder's has no end.
#[test]
fn a_row_there_is_no_address_whatever_it_is_called() {
    let page = || Some(Place::page(&format!("https://{SITE}/"), None));
    let gives = "which can give a file (it can't be told which) to the website";
    let chosen = "With “File name:”: “old”. Selected: “way”";
    for row in ["rowfile", "notes.txt", "example.com", "New folder"] {
        let read = asks(row, page(), ("open", row, ""));
        assert_eq!(read, format!("open “{row}”, {gives} on {SITE}. {chosen}"));
        let read = asks(row, page(), ("click", row, ""));
        assert_eq!(read, format!("click “{row}” in a list, {gives} on {SITE}. {chosen}"));
    }
    for (step, does) in [
        (("click", "Open", ""), "click “Open”"),
        (("press", "return", ""), "press return, which uses “Open”"),
    ] {
        assert_eq!(asks("rowfile", page(), step), format!("{does}, {gives} on {SITE}. {chosen}"));
    }
    let keys = asks("rowfile", page(), ("press", "alt+o", ""));
    assert!(keys.ends_with(&format!("{gives} (alt+o) on {SITE}. {chosen}")), "{keys}");
}

#[test]
fn a_website_that_cannot_be_told_is_said_to_be() {
    let read = asks("rowfile", None, ("open", "rowfile", ""));
    assert!(read.contains("on a website that can't be told") && !read.contains("ring twice"), "{read}");
}

/// With the cursor on the page a key can be for either, so all of it is told.
#[test]
fn a_key_that_may_be_for_the_page_tells_the_page_too() {
    for focus in [Some(1003), None, Some(9999)] {
        let page = Some(Place::page("https://other.example.com/", None));
        let desk = desk("rowfile", page);
        desk.fake.world().apps[0].focus = focus.map(Id);
        desk.person.yes.store(false, Ordering::SeqCst);
        let out = desk.does(&[("press", "alt+o", "")]);
        let asked = desk.person.asked.lock().unwrap().clone();
        assert!(out.failed && desk.record().is_empty(), "{focus:?}: {}", out.text);
        let both = |t: &str| t.contains(SITE) && t.contains("other.example.com") && t.contains("ring twice");
        let whole = asked.iter().any(|q| both(&q.what));
        assert!(whole || focus != Some(1003) && asked.is_empty(), "{focus:?}: {asked:?} {}", out.text);
    }
}
