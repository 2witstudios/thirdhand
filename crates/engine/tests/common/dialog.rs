//! A page with a dialog in it: things to choose, a button that commits them and one that refuses.

use std::sync::atomic::Ordering;

use engine::risk::Risk;
use engine::rules::{Caller, Where};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role, Site, Tick};

use super::form::{PAGE, Step, on};
use super::{Desk, SITE, known};

pub const CREATE: Step = ("click", "Create", "");
pub const PHONE: Step = ("click", "Phone", "");

pub fn off(mut c: Widget) -> Widget {
    (c.control.tick, c.knows.tick) = (Some(Tick::Off), Some(Tick::Off));
    c
}

pub fn deep(mut c: Widget, depth: u8) -> Widget {
    c.control.depth = depth;
    c
}

/// As deep as what stands in the dialog.
pub fn inside_it(c: Widget) -> Widget {
    deep(c, 2)
}

/// A dialog on a page: a box, one that is on, two to choose from, a list, and what commits and refuses.
pub fn dialog() -> Vec<Widget> {
    let inside = [
        off(w(Role::Checkbox, "Phone")),
        on(w(Role::Checkbox, "Needs a second look")),
        off(w(Role::Radio, "Store release")),
        w(Role::Popup, "Bundle").offers(&["First", "Second"]),
        w(Role::Button, "Cancel").does(closes()),
        w(Role::Button, "Create").does(closes()),
    ];
    let mut all = vec![deep(w(Role::Dialog, "New App"), 1)];
    all.extend(inside.into_iter().map(inside_it));
    all
}

/// It is what the dialog in `page` stands at: 3 to 9.
pub fn closes() -> Vec<Does> {
    (3..10).map(|id| Does::Show(id, false)).collect()
}

/// A browser with a page that has these on it, the first with id 3. The site and the app were allowed, and nothing else.
pub fn page(widgets: Vec<Widget>) -> Desk {
    let mut all = vec![w(Role::Window, "Shop"), w(Role::Page, "Shop").at(PAGE)];
    all.extend(widgets.into_iter().map(|c| if c.control.place.is_page() { c } else { c.at(PAGE) }));
    let mut app = FakeApp::new(1, "Browser", all);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = known(Caller::default());
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

pub fn with(more: Vec<Widget>) -> Desk {
    page([dialog(), more].concat())
}

/// What was asked in this call, each with why.
pub fn asked(desk: &Desk, steps: &[(&str, &str, &str)]) -> Vec<(Risk, String)> {
    desk.person.asked.lock().unwrap().clear();
    let out = desk.does(steps);
    assert!(!out.failed, "{}", out.text);
    desk.person.asked.lock().unwrap().iter().map(|q| (q.risk, q.what.clone())).collect()
}

pub fn once(all: &[(Risk, String)], button: &str, says: &str) {
    let [(_, what)] = all else { panic!("{all:?}") };
    assert!(what.contains(button) && what.contains(says), "{what}");
}

pub fn site() -> Where {
    Where::Site(Site::Host(SITE.into()))
}
