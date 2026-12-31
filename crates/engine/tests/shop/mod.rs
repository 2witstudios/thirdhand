//! A page whose button brings up the system's window for files, with a field for the path or with rows.
// Each test uses a part of it.
#![allow(dead_code)]

#[cfg(unix)]
pub(crate) mod made;

use std::sync::atomic::Ordering;

use engine::Outcome;
use engine::rules::{What, Where, Whose};
use hands::fake::{Does, FakeApp, Opens, Widget, w};
use hands::{Kind, Place, Role, Site};

use super::common::{Desk, SITE, allows};

pub(crate) const TAXES: &str = "C:\\made-up\\papers\\taxes 2026.pdf";
pub(crate) const NOTES: &str = "/made-up/papers/notes.txt";
pub(crate) const THEIRS: &str = "C:\\made-up\\papers\\diary.txt";
pub(crate) const BUTTON: u64 = 3;
pub(crate) const DIALOG: u64 = 4;
pub(crate) const FIELD: u64 = 5;
pub(crate) const ROW: u64 = 6;
pub(crate) const OPEN: u64 = 7;

/// A page whose button brings up the window for files.
pub(crate) fn desk() -> Desk {
    with(Vec::new())
}

/// The same with more in the window for files.
pub(crate) fn with(more: Vec<Widget>) -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let page = |widget| {
        let mut widget = deep(widget, 1);
        widget.control.place = Place::page(&format!("https://{SITE}/"), None);
        widget
    };
    let last = OPEN + 1 + more.len() as u64;
    let all = |on| (DIALOG..=last).map(move |n| Does::Show(n, on));
    let shut: Vec<Does> =
        [Does::Record(format!("opened {{{FIELD}}}"))].into_iter().chain(all(false)).collect();
    let later = |does: Does| Does::Later(300, Box::new(does));
    let mut widgets = vec![
        deep(w(Role::Window, "Shop"), 0),
        page(w(Role::Page, "Shop")),
        page(w(Role::Button, "Photo: No file chosen").does(all(true).map(later).collect())),
        // A window of its own, as both systems have it.
        deep(w(Role::Dialog, "Open"), 0),
        deep(w(Role::Combo, "File name:"), 1).holds(THEIRS),
        deep(w(Role::Row, "taxes 2026.pdf"), 2).does(vec![Does::Say(FIELD, TAXES.into())]),
        deep(w(Role::Button, "Open"), 1).does(shut),
        deep(w(Role::Button, "Cancel"), 1).does(all(false).collect()),
    ];
    widgets.extend(more);
    for widget in &mut widgets[3..] {
        widget.hidden = true;
    }
    let mut app = FakeApp::new(1, "Browser", widgets);
    app.app.kind = Kind::Browser;
    let disk = [TAXES, NOTES, THEIRS].map(|path| (path.to_owned(), path.to_owned())).to_vec();
    let page = Some(Place::page(&format!("https://{SITE}/"), None));
    app.opens = Some(Opens { by: (FIELD, OPEN), disk, page, ..Opens::default() });
    let mut desk = Desk::new(vec![app]);
    // What the page's button does is another question.
    desk.caller.kept.push(allows("unclear", Some(What::Unclear), Where::Site(Site::Host(SITE.into()))));
    desk
}

pub(crate) fn choose(desk: &Desk, target: &str, path: &str) -> Outcome {
    desk.does(&[("choose", target, path)])
}

pub(crate) fn asked(desk: &Desk) -> Vec<String> {
    desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect()
}

pub(crate) const PLACE: u64 = 9;
pub(crate) const DEEP: u64 = 10;
pub(crate) const WAY: u64 = 11;

/// The window without a field: its places, a plain folder called like a website, and what may be neither.
pub(crate) fn rows() -> Desk {
    let row = |label: &str| {
        let mut row = w(Role::Row, label).does(vec![Does::Record(format!("shows {label}"))]);
        row.control.depth = 1;
        row
    };
    let mut desk = with(["Downloads", "shop.example.org", "way"].map(row).to_vec());
    let mut opens = desk.fake.world().apps[0].opens.clone().unwrap();
    (opens.bare, opens.rows, opens.folders) = (true, vec![ROW], vec![PLACE, DEEP]);
    desk.fake.world().apps[0].opens = Some(opens);
    desk.caller.agent = Some(Whose::Agent("studio".into(), "one".into()));
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk.person.yes.store(true, Ordering::Relaxed);
    let out = desk.does(&[("click", "Photo: No file chosen", ""), ("wait", "Downloads", "")]);
    assert!(!out.failed, "{}", out.text);
    desk.person.asked.lock().unwrap().clear();
    desk
}
