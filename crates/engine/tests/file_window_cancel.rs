//! To close the system's own window for files gives nobody anything, so it isn't asked about. Only its own button does that,
//! which the platform knows by the system's marks, and Escape by itself with the cursor in there.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, allows};
use engine::rules::Where;
use hands::fake::{FakeApp, Opens, Widget, w};
use hands::{Id, Kind, Place, Role};

const SITE: &str = "https://club.example.org/";
const FIELD: u64 = 5;
const OPEN: u64 = 6;

/// A page with a button and a field, and over it a window for files: the system's, or one that the page draws.
fn desk(own: bool) -> Desk {
    let page = |widget: Widget, depth| deep(widget, depth).at(SITE);
    let over = |widget, depth| if own { deep(widget, depth) } else { page(widget, depth) };
    let mut app = FakeApp::new(
        1,
        "Browser",
        vec![
            w(Role::Window, "Club"),
            page(w(Role::Page, "Club"), 1),
            page(w(Role::Field, "Name"), 2),
            over(w(Role::Dialog, "Open"), 1),
            over(w(Role::Combo, "File name:"), 2),
            over(w(Role::Button, "Open"), 2),
            over(w(Role::Button, "Cancel"), 2),
            over(w(Role::Group, "Files"), 2),
            over(w(Role::Button, "No"), 3),
            over(w(Role::Button, "Other places"), 2),
        ],
    );
    app.app.kind = Kind::Browser;
    app.opens =
        own.then(|| Opens { by: (FIELD, OPEN), disk: Vec::new(), page: Some(Place::page(SITE, None)) });
    app.focus = Some(Id(1000 + FIELD));
    let mut desk = Desk::new(vec![app]);
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk
}

fn deep(mut widget: Widget, depth: u8) -> Widget {
    widget.control.depth = depth;
    widget
}

/// How often the person was asked about this step.
fn asked(desk: &Desk, does: (&'static str, &'static str, &'static str)) -> usize {
    let out = desk.does(&[does]);
    let asked = desk.person.asked.lock().unwrap().len();
    assert!(asked > 0 || !out.failed, "{does:?}: {}", out.text);
    asked
}

const CANCEL: (&str, &str, &str) = ("click", "Cancel", "");
const ESCAPE: (&str, &str, &str) = ("press", "escape", "");

#[test]
fn its_own_button_and_escape_ask_nothing() {
    for does in [CANCEL, ESCAPE] {
        assert_eq!(asked(&desk(true), does), 0, "{does:?}");
    }
}

#[test]
fn nothing_else_in_there_is_let_off() {
    // A folder can be called so.
    for does in [("click", "No", ""), ("click", "Other places", ""), ("press", "cmd+escape", "")] {
        assert_eq!(asked(&desk(true), does), 1, "{does:?}");
    }
}

#[test]
fn escape_on_the_page_beside_it_is_asked_about() {
    let desk = desk(true);
    desk.fake.world().apps[0].focus = Some(Id(1003));
    assert_eq!(asked(&desk, ESCAPE), 1);
}

#[test]
fn a_window_that_the_page_draws_is_asked_about() {
    for does in [CANCEL, ESCAPE] {
        assert_eq!(asked(&desk(false), does), 1, "{does:?}");
    }
}

/// It may be the person's own, with files chosen in it.
#[test]
fn a_window_that_no_page_is_known_to_have_asked_with_is_asked_about() {
    for does in [CANCEL, ESCAPE] {
        let desk = desk(true);
        desk.fake.world().apps[0].opens.as_mut().unwrap().page = None;
        assert_eq!(asked(&desk, does), 1, "{does:?}");
    }
}

#[test]
fn a_window_without_the_systems_marks_is_asked_about() {
    for does in [CANCEL, ESCAPE] {
        let desk = desk(true);
        desk.fake.world().apps[0].opens = None;
        assert_eq!(asked(&desk, does), 1, "{does:?}");
    }
}
