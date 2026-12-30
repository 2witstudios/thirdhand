//! A browser with one page or none, and a page's question in a field of the browser's own. What the windows look like is
//! what #112 recorded of four browsers.
#![allow(dead_code, unreachable_pub, clippy::unwrap_used, clippy::panic)]

use std::sync::atomic::Ordering;

use engine::Outcome;
use engine::rules::{Answer, Caller, Level, Rule, Where};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role, Site};

use crate::common::{Desk, allows};

pub const SHOP: &str = "https://shop.example/";
pub const ASKS: &str = "What is the code on the back?";

/// Whether this speaks of a page that can't be told, or of a cursor in one.
pub fn untold(text: &str) -> bool {
    ["a website that can't be told", "a page whose website can't be told"].iter().any(|s| text.contains(s))
}
pub type Step = (&'static str, &'static str, &'static str);
pub const RETURN: Step = ("press", "return", "");

pub fn does(mut widget: Widget, depth: u8) -> Widget {
    widget.control.depth = depth;
    if widget.control.role == Role::Button { widget.does(vec![Does::Record("done".into())]) } else { widget }
}

/// The browser's own buttons and its field for addresses.
pub fn bar(address: &str) -> Vec<Widget> {
    let mut all = vec![w(Role::Window, "Shop"), w(Role::Field, "Address and search bar").holds(address)];
    all.extend(
        ["Back", "Reload this page", "New Tab", "Share", "Downloads"]
            .map(|name| does(w(Role::Button, name), 1)),
    );
    all
}

/// A question of a page's, as the browser puts it into a group of its own. One has its text in a field beside the one to
/// fill in, which has no name, and the others make it that field's name.
pub fn prompt(says: &str, named: bool) -> Vec<Widget> {
    let mut text = w(Role::Area, "").holds(says);
    let mut all = vec![does(w(Role::Group, if named { "bank.example says" } else { "" }), 1)];
    if !named {
        text.control.depth = 2;
        all.push(text);
    }
    all.push(does(w(Role::Field, if named { says } else { "" }), 2));
    all.extend(["Cancel", "OK"].map(|name| does(w(Role::Button, name), 2)));
    all
}

/// The same in a small window of its own, with nothing around the field and its buttons.
pub fn window(says: &str) -> Vec<Widget> {
    let mut all = prompt(says, true);
    all[0] = w(Role::Window, "bank.example says");
    all
}

pub fn page() -> Widget {
    w(Role::Page, "Shop").at(SHOP)
}

pub fn rule(answer: Answer, host: &str) -> Rule {
    Rule { answer, ..allows("host", None, Where::Site(Site::Host(host.into()))) }
}

/// One who may be in every app and in the shop, and never at the bank. At Full, or asked about the rest.
pub fn desk(level: Level, all: Vec<Widget>) -> Desk {
    let mut app = FakeApp::new(1, "App", all);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = Caller::at(level);
    desk.caller.layers[0].rules =
        vec![rule(Answer::Never, "bank.example"), rule(Answer::Allow, "shop.example")];
    desk.caller.layers[0].rules.push(allows("app", None, Where::AnyApp));
    desk
}

/// With the cursor in the field of the page's question, or else in the one for addresses.
pub fn at_field(desk: Desk) -> Desk {
    let fields = |w: &&Widget| w.control.role == Role::Field;
    let id = desk.fake.world().apps[0]
        .widgets
        .iter()
        .filter(fields)
        .max_by_key(|w| w.control.depth)
        .map(|w| w.control.id);
    desk.fake.world().apps[0].focus = id;
    desk
}

/// Whether nothing was done, and nobody could have said yes to it.
pub fn stopped(desk: &Desk, out: &Outcome) -> bool {
    desk.person.yes.store(true, Ordering::SeqCst);
    out.failed && desk.record().is_empty() && desk.fake.world().journal.is_empty()
}

pub trait Asked {
    fn without_never(self) -> Desk;
    fn asked(&self) -> Vec<String>;
}

impl Asked for Desk {
    fn without_never(mut self) -> Desk {
        self.caller.layers[0].rules.remove(0);
        self
    }
    fn asked(&self) -> Vec<String> {
        self.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect()
    }
}

/// What the agent hears of its one step.
pub fn receipt(out: &engine::Outcome) -> &str {
    out.text.lines().find(|line| line.starts_with("1. ")).unwrap()
}

pub fn back_again(desk: &Desk) {
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.widgets.iter_mut().filter(|w| w.control.in_page()).for_each(|w| w.hidden = false);
    app.pageless.clear();
}
