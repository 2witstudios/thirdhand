//! A form on a page, where only what the agent chose is asked about.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use engine::guard::Permit;
use engine::rules::{Caller, What, Where};
use engine::{Engine, Limits};
use hands::fake::{Does, Fake, FakeApp, Widget, w};
use hands::{Action, Answer, Hands, Id, Kind, Role, Site, Tick, Trouble};

use super::odd::Odd;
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
    let places = [site(), Where::AnyApp]
        .into_iter()
        .flat_map(|p| [What::Unclear, What::Keep, What::Send].map(|what| (p.clone(), what)));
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

/// A form with these, `save` and the browser's address. Behind it is another page, on the same website.
pub fn with_address(widgets: Vec<Widget>) -> Desk {
    assert_eq!(widgets.len(), 1, "`goes` counts on it");
    let more = [save(), w(Role::Combo, "Address"), save().hidden(), w(Role::Text, "Orders").hidden()];
    let desk = page([widgets, more.into()].concat());
    desk.fake.world().apps[0].focus = Some(Id(1005));
    desk
}

/// What going to that other page does.
pub fn goes() -> Vec<Does> {
    (2..8).filter(|id| *id != 5).map(|id| Does::Show(id, id > 5)).collect()
}

/// What this key does in the app.
pub fn keys(desk: &mut Desk, does: impl Fn(&str) -> Vec<Does> + Send + Sync + 'static) {
    let act = Box::new(move |fake: &Fake, permit: Permit, until| {
        let key = if let Action::Keys(chord, _) = permit.action() { Some(chord.to_string()) } else { None };
        let all = key.map_or(Vec::new(), |key| does(&key));
        if all.is_empty() {
            return fake.act(permit, until);
        }
        // The fake knows of none of these keys, but for whether it needs the front.
        if let Err(needs @ Trouble::NeedsFront(_)) = fake.act(permit, until) {
            return Err(needs);
        }
        all.into_iter().for_each(|d| fake.world().by_itself(1, Duration::ZERO, d));
        Ok(Answer::Handled)
    });
    desk.engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
}
