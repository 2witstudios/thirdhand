//! The question names the window that the step is in: a browser can have several on one website, and only their names tell
//! them apart.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::{Desk, SITE, allows};
use engine::rules::Where;
use hands::fake::{FakeApp, Widget, w};
use hands::{Id, Kind, Role};

const SHARE: u64 = 12;

/// Two windows with a page each, that are called this, and "Share" in the second. A third control of the browser's own is "Send".
fn desk(kind: Kind, called: [&str; 2], tabs: [&str; 2]) -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let mut all = Vec::new();
    for (i, (name, tab)) in called.into_iter().zip(tabs).enumerate() {
        let page = |widget: Widget| {
            if kind == Kind::Browser { widget.at(&format!("https://{SITE}/")) } else { widget }
        };
        let mut tab = deep(w(Role::Tab, tab), 1);
        tab.control.selected = true;
        all.extend([
            deep(w(Role::Window, name), 0),
            tab,
            deep(page(w(Role::Page, tabs[i])), 1),
            deep(page(w(Role::Field, "Note").holds("abc")), 2),
            deep(page(w(Role::Dialog, "Access")), 2),
            deep(page(w(Role::Button, ["Archive", "Share"][i])), 3),
        ]);
    }
    let mut app = FakeApp::new(1, "App", all);
    app.app.kind = kind;
    let mut desk = Desk::new(vec![app]);
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk
}

/// The window that the one question about this step names, and all it says.
fn named(desk: &Desk, cursor: Option<u64>, step: (&str, &str, &str)) -> (String, String) {
    desk.person.yes.store(false, Ordering::SeqCst);
    desk.fake.world().apps[0].focus = cursor.map(|n| Id(1000 + n));
    let out = desk.does(&[step]);
    let asked = desk.person.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "{step:?}: {asked:?} {}", out.text);
    (asked[0].window.clone(), asked[0].what.clone())
}

#[test]
fn it_is_the_one_that_the_step_is_in() {
    let (party, budget) = ("Party - Browser", "Budget - Browser");
    for (called, tabs) in [([party, budget], ["Party", "Budget"]), ([budget, party], ["Budget", "Party"])] {
        let desk = desk(Kind::Browser, called, tabs);
        // By the button, wherever the cursor is.
        let (window, says) = named(&desk, Some(4), ("click", "Share", ""));
        assert!(window == called[1] && !says.contains("Selected"), "{window}: {says}");
    }
    // A key goes to the one with the cursor.
    for (cursor, name) in [(6, party), (SHARE, budget)] {
        let desk = desk(Kind::Browser, [party, budget], ["Party", "Budget"]);
        assert_eq!(named(&desk, Some(cursor), ("press", "return", "")).0, name);
    }
}

/// Where it can be either, a wrong name is worse than none. If both are called the same, that is its name.
#[test]
fn it_names_none_if_it_can_be_one_of_two() {
    for (called, name) in [(["Party", "Budget"], ""), (["Budget", "Budget"], "Budget")] {
        let desk = desk(Kind::Ordinary, called, ["Party", "Budget"]);
        assert_eq!(named(&desk, None, ("press", "cmd+shift+k", "")).0, name);
    }
}

/// The browser's own tab is called like the page. It is told where the name of the window doesn't say that: a person can give a
/// window another name.
#[test]
fn the_tab_is_told_if_the_window_is_called_something_else() {
    for (called, told) in [("Budget - Browser", false), ("Work", true)] {
        let desk = desk(Kind::Browser, ["Party - Browser", called], ["Party", "Budget"]);
        let (window, says) = named(&desk, None, ("click", "Share", ""));
        assert_eq!((window.as_str(), says.ends_with("Selected: “Budget”")), (called, told), "{says}");
    }
}
