//! A form on a page, where only what the agent chose is asked about.

use std::sync::atomic::Ordering;

use engine::rules::{Caller, What, Where};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role, Site, Tick};

use super::{Desk, SITE, allows, known};

pub type Step = (&'static str, &'static str, &'static str);

pub const PAGE: &str = "https://example.com/";
pub const SAVE: Step = ("click", "Save", "");

/// A page in a browser with these on it, the first with id 3. Whatever isn't known, or sends, goes unasked.
pub fn page(widgets: Vec<Widget>) -> Desk {
    let own = |w: &Widget| w.control.place.is_page() || w.control.label == "Address";
    let on_page = |w: Widget| if own(&w) { w } else { w.at(PAGE) };
    let mut all = vec![w(Role::Window, "Shop"), w(Role::Page, "Shop").at(PAGE)];
    all.extend(widgets.into_iter().map(on_page));
    let mut app = FakeApp::new(1, "Browser", all);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = known(Caller::default());
    let site = || Where::Site(Site::Host(SITE.into()));
    let places =
        [site(), Where::AnyApp].into_iter().flat_map(|p| [(p.clone(), What::Unclear), (p, What::Send)]);
    desk.caller.kept.extend(places.map(|(place, what)| allows("kept", Some(what), place)));
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

pub fn save() -> Widget {
    w(Role::Button, "Save").does(vec![Does::Record("saved".into())])
}

pub fn on(mut c: Widget) -> Widget {
    (c.control.tick, c.knows.tick) = (Some(Tick::On), Some(Tick::On));
    c
}

pub fn list(name: &str) -> Widget {
    w(Role::Popup, name).offers(&["Private", "Unlisted", "Public"])
}

pub fn hide(desk: &Desk, id: u64, hidden: bool) {
    desk.fake.world().apps[0].nth(id).unwrap().hidden = hidden;
}

pub fn does(desk: &Desk, steps: &[Step]) {
    let out = desk.does(steps);
    assert!(!out.failed, "{}", out.text);
}

/// How often the person was asked. What isn't known goes unasked here, so each time it is about what was chosen.
pub fn asks(desk: &Desk, steps: &[Step]) -> usize {
    desk.person.asked.lock().unwrap().clear();
    does(desk, steps);
    desk.person.asked.lock().unwrap().len()
}
