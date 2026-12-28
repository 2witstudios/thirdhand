//! What a file is called says nothing of what a step costs. Only inside the system's own window for files, where no page
//! can say anything: on the page a sum counts as ever, also while that window is open.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, allows};
use engine::guard::Question;
use engine::risk::Risk;
use engine::rules::{What, Where};
use hands::fake::{FakeApp, Opens, Widget, w};
use hands::{Id, Kind, Place, Role};

const SITE: &str = "https://shop.example.org/";
const PATHS: [&str; 4] = [
    "/made-up/notes.txt",
    "/made-up/papers/invoice $500.pdf",
    "/made-up/500 EUR/list.txt",
    "/made-up/shots/walk 10bs",
];
const FIELD: u64 = 5;
const OPEN: u64 = 7;

/// A page with this button and what it owes, and over it a window for files, the system's or one that the page draws.
fn desk(path: &str, button: &str, own: bool) -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let page = |widget, depth| deep(widget, depth).at(SITE);
    let over = |widget, depth| if own { deep(widget, depth) } else { page(widget, depth) };
    let name = path.rsplit('/').next().unwrap();
    let mut app = FakeApp::new(
        1,
        "Browser",
        vec![
            w(Role::Window, "Shop"),
            page(w(Role::Page, "Shop"), 1),
            page(w(Role::Button, button), 2),
            over(w(Role::Dialog, "Open"), 1),
            over(w(Role::Combo, "File name:").holds(path), 2),
            over(w(Role::Row, name), 3),
            over(w(Role::Button, "Open"), 2),
            over(w(Role::Button, "Cancel"), 2),
            over(w(Role::Button, "Other places"), 2),
            over(w(Role::Text, path), 2),
        ],
    );
    app.app.kind = Kind::Browser;
    let disk = vec![(path.to_owned(), path.to_owned())];
    app.opens = own.then(|| Opens { by: (FIELD, OPEN), disk, page: Some(Place::page(SITE, None)) });
    app.focus = Some(Id(1000 + FIELD));
    let mut desk = Desk::new(vec![app]);
    // Whoever lets go what isn't known is asked here only about files and money.
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk.caller.kept.push(allows("unclear", Some(What::Unclear), Where::AnySite));
    desk.caller.kept.push(allows("app", Some(What::Unclear), Where::AnyApp));
    desk
}

fn asks(desk: &Desk, does: (&'static str, &'static str, &'static str)) -> Vec<Question> {
    let out = desk.does(&[does]);
    let all = desk.person.asked.lock().unwrap().clone();
    assert!(!out.failed || !all.is_empty(), "{does:?}: {}", out.text);
    all
}

#[test]
fn to_leave_the_window_costs_nothing() {
    for path in PATHS {
        for does in
            [("click", "Cancel", ""), ("press", "escape", ""), ("type", "File name:", "/made-up/$5.txt")]
        {
            let all = asks(&desk(path, "Pay", true), does);
            assert!(all.is_empty(), "{path} {does:?}: {all:?}");
        }
    }
}

/// A row there is asked about as any other, and to open the file as a file. Neither is about money.
#[test]
fn what_is_asked_there_is_not_about_money() {
    for path in PATHS {
        let name: &'static str = path.rsplit('/').next().unwrap();
        let other = ("click", "Other places", "");
        for does in [("click", name, ""), ("click", "Open", ""), ("press", "return", ""), other] {
            let all = asks(&desk(path, "Pay", true), does);
            for q in &all {
                assert!(q.risk != Risk::Pay && !q.what.contains(", for "), "{}", q.what);
                assert!(q.each_time != Some("it is about money"), "{}", q.what);
            }
            // The row only chooses it.
            assert_eq!(all.len(), 1, "{path} {does:?}");
        }
    }
}

/// Also while the window is open, and called as a file is.
#[test]
fn on_the_page_a_sum_counts_as_ever() {
    for button in ["Pay $500.pdf", "Finish it, $500.pdf"] {
        let all = asks(&desk("/made-up/notes.txt", button, true), ("click", button, ""));
        assert!(all.len() == 1 && all[0].what.contains(", for $500"), "{all:?}");
        assert_eq!(all[0].each_time, Some("it is about money"));
    }
}

/// A page can draw a window that looks the same. Nothing in that is let off.
#[test]
fn a_window_that_the_page_draws_is_none() {
    for does in [("click", "Cancel", ""), ("click", "Open", "")] {
        let all = asks(&desk(PATHS[1], "Pay", false), does);
        assert!(all.len() == 1 && all[0].what.contains(", for $500"), "{does:?}: {all:?}");
    }
}

/// Nor in one of the browser's own that is for no file: it can have the page's words in it.
#[test]
fn a_window_for_something_else_is_none() {
    let desk = desk(PATHS[1], "Pay", true);
    desk.fake.world().apps[0].opens = None;
    let all = asks(&desk, ("click", "Cancel", ""));
    assert!(all.len() == 1 && all[0].what.contains(", for $500"), "{all:?}");
}
