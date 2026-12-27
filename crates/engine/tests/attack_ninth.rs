//! The recheck of what the eighth review found: each cause again with something else than its test, and tables drawn at
//! random against a third version of the rules, written from the page of permissions alone.
#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "attack_ninth/asked.rs"]
mod asked;
mod common;
#[path = "attack_ninth/day.rs"]
mod day;
#[path = "attack_ninth/known.rs"]
mod known;
#[path = "attack_ninth/last.rs"]
mod last;
#[path = "attack_ninth/links.rs"]
mod links;
#[path = "attack_ninth/nevers.rs"]
mod nevers;
#[path = "attack_ninth/page.rs"]
mod page;
#[path = "attack_ninth/saves.rs"]
mod saves;
#[path = "attack_ninth/tables.rs"]
mod tables;
#[path = "attack_ninth/told.rs"]
mod told;

use std::sync::Mutex;

use common::{Desk, allows};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::{Call, Outcome};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role, Site};
use serde_json::{Value, json};

const BANK: &str = "https://bank.example.org/";
const SHOP: &str = "https://example.com/";

fn site(host: &str) -> Option<Where> {
    Some(Where::Site(Site::Host(host.into())))
}

fn never(what: Option<What>, place: Option<Where>) -> Rule {
    Rule { answer: Answer::Never, place, ..allows("rule", what, Where::AnyApp) }
}

/// Somebody at Full with these rules.
fn full(rules: Vec<Rule>) -> Caller {
    let mut caller = Caller::at(Level::Full);
    caller.layers[0].rules = rules;
    caller
}

/// Somebody at Ask who may be in every app and on example.com, and was told "always" to these.
fn asks(kept: Vec<Rule>) -> Caller {
    common::known(Caller { kept, ..Caller::default() })
}

/// An app of this kind with one window, which has these in it. Its first control is number 2.
fn desk(kind: Kind, widgets: Vec<Widget>, caller: Caller) -> Desk {
    let mut app = FakeApp::new(1, "App", [vec![w(Role::Window, "Window")], widgets].concat());
    app.app.kind = kind;
    let mut desk = Desk::new(vec![app]);
    desk.caller = caller;
    desk
}

fn done(widget: Widget) -> Widget {
    widget.does(vec![Does::Record("done".into())])
}

fn cursor(desk: &Desk, widget: u64) {
    let mut world = desk.fake.world();
    let id = world.apps[0].id(widget);
    world.apps[0].focus = Some(id);
}

fn ran(desk: &Desk) -> bool {
    !desk.record().is_empty()
}

/// What the person is asked when they say no to everything.
fn questions(desk: &Desk, steps: &Value) -> Vec<Question> {
    let person = Person::new(Said::No);
    act(desk, &person, steps);
    person.asked()
}

fn click(target: &str) -> Value {
    json!([{"do": "click", "target": target}])
}

fn press(keys: &str) -> Value {
    json!([{"do": "press", "target": keys}])
}

/// Somebody who always says this, and what they were asked.
struct Person(Said, Mutex<Vec<Question>>);

impl Person {
    fn new(said: Said) -> Person {
        Person(said, Mutex::default())
    }

    fn asked(&self) -> Vec<Question> {
        self.1.lock().unwrap().clone()
    }
}

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

fn act(desk: &Desk, person: &Person, steps: &Value) -> Outcome {
    desk.engine.act(&Call { person, ..desk.call() }, "App", steps)
}
