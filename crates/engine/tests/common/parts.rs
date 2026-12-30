//! A page of one website with parts of others in it, in a browser, and what a call came to with the questions there were.

use std::sync::Mutex;

use engine::guard::{Ask, Question, Said};
use engine::rules::Where;
use engine::{Call, Outcome};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Place, Role};
use serde_json::Value;

use super::Desk;

pub const SHOP: &str = "https://example.com/";
pub const PAY: &str = "https://pay.example.net/";
pub const FERRIES: &str = "https://ferries.example.net/";
pub const UNTOLD: &str = "a website that can't be told";
pub const PARTS: &str =
    ", and all parts of its page whose website can't be told (they may be its own or from elsewhere)";

pub const OWN: &str = "open and use example.com";
/// The one about the part that [`shop`] has.
pub const PART: &str = "open and use pay.example.net in example.com. Any longer yes is for pay.example.net anywhere, and not only there";

/// The question about the part of a website in these pages, the innermost first.
pub fn asks(part: &str, around: &str) -> String {
    format!("open and use {part} in {around}. Any longer yes is for {part} anywhere, and not only there")
}

/// Answers so, and remembers what was asked.
pub struct Reads<'a>(pub &'a (dyn Fn(&Question) -> Said + Sync), pub Mutex<Vec<Question>>);

impl Ask for Reads<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        let mut asked = self.1.lock().unwrap();
        asked.push(question.clone());
        assert!(asked.len() < 20, "asked without end: {question:?}");
        (self.0)(question)
    }
}

/// The place of a page in others, the innermost first.
pub fn place(addresses: &[&str]) -> Place {
    addresses.iter().rev().fold(Place::App, |around, at| Place::page(at, Some(&around)))
}

pub fn on(mut widget: Widget, addresses: &[&str]) -> Widget {
    widget.control.place = place(addresses);
    widget
}

pub fn button(name: &str, addresses: &[&str]) -> Widget {
    on(w(Role::Button, name), addresses).does(vec![Does::Record(name.into())])
}

pub fn text(says: &str, addresses: &[&str]) -> Widget {
    on(w(Role::Text, "").holds(says), addresses)
}

pub fn browser(widgets: Vec<Widget>) -> Desk {
    let mut app = FakeApp::new(1, "App", widgets);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = super::here();
    desk
}

/// A page with a button, and in it one of another website with the button "Bold".
pub fn shop(more: Vec<Widget>) -> Desk {
    let widgets = vec![
        w(Role::Window, "Shop"),
        on(w(Role::Page, "Shop"), &[SHOP]),
        button("Next page", &[SHOP]),
        on(w(Role::Page, "inner card"), &[PAY, SHOP]),
        button("Bold", &[PAY, SHOP]),
    ];
    browser(widgets.into_iter().chain(more).collect())
}

pub fn site(address: &str) -> Where {
    Where::Site(place(&[address]).sites()[0].clone())
}

/// What a call came to, with the questions there were.
pub struct Heard {
    pub out: Outcome,
    pub asked: Vec<Question>,
}

impl Heard {
    pub fn asked(&self) -> Vec<&str> {
        self.asked.iter().map(|q| q.what.as_str()).collect()
    }
}

pub fn look(desk: &Desk, said: Said, filter: Option<&str>) -> Heard {
    let person = Reads(&|_| said, Mutex::default());
    let out = desk.engine.look(&Call { person: &person, ..desk.call() }, Some("App"), None, filter);
    Heard { out, asked: person.1.into_inner().unwrap() }
}

pub fn act(desk: &Desk, said: Said, steps: &[(&str, &str, &str)]) -> Heard {
    act_as(desk, &|_| said, steps)
}

pub fn act_as(desk: &Desk, says: &(dyn Fn(&Question) -> Said + Sync), steps: &[(&str, &str, &str)]) -> Heard {
    let steps: Value = steps.iter().map(|s| super::step(*s)).collect();
    let person = Reads(says, Mutex::default());
    let out = desk.engine.act(&Call { person: &person, ..desk.call() }, "App", &steps);
    Heard { out, asked: person.1.into_inner().unwrap() }
}

/// The agent has seen the page once, and so was told the name of the part in it; and then the part by its name.
pub fn told(desk: &Desk, name: &str) {
    let first = look(desk, Said::Once, None);
    assert!(first.out.text.contains(name) && !first.out.text.contains("Bold"), "{}", first.out.text);
    let part = look(desk, Said::Once, Some(name));
    assert!(part.out.text.contains("\"Bold\""), "{}", part.out.text);
}
