//! What an eighth review found, by somebody who had seen none of the others. Each test says what is right by the
//! page of permissions and by `docs/contract.md` §6. The folder has them by what is broken; `held` has what isn't.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "attack_eighth/cost.rs"]
mod cost;
#[path = "attack_eighth/covers.rs"]
mod covers;
#[path = "attack_eighth/hears.rs"]
mod hears;
#[path = "attack_eighth/held.rs"]
mod held;
#[path = "attack_eighth/nevers.rs"]
mod nevers;
#[path = "attack_eighth/tells.rs"]
mod tells;
#[path = "attack_eighth/unasked.rs"]
mod unasked;

use std::sync::Mutex;

use common::{Desk, allows};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::{Call, Outcome};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Control, Id, Kind, Role, Site};
use serde_json::{Value, json};

const BANK: &str = "https://bank.example.org/";
const SHOP: &str = "https://example.com/";

fn site(host: &str) -> Where {
    Where::Site(Site::Host(host.into()))
}

fn rule(answer: Answer, what: Option<What>, place: Option<Where>) -> Rule {
    Rule { answer, place, ..allows("rule", what, Where::AnyApp) }
}

fn never(what: Option<What>, place: Option<Where>) -> Rule {
    rule(Answer::Never, what, place)
}

/// This, noted by the app when it is done.
fn does(widget: Widget, what: &str) -> Widget {
    widget.does(vec![Does::Record(what.into())])
}

fn deep(mut widget: Widget, depth: u8) -> Widget {
    widget.control.depth = depth;
    widget
}

/// An app of this kind with one window, which has these in it. Its first control is number 2.
fn desk(kind: Kind, widgets: Vec<Widget>, caller: Caller) -> Desk {
    let mut app = FakeApp::new(1, "App", [vec![w(Role::Window, "Window")], widgets].concat());
    app.app.kind = kind;
    let mut desk = Desk::new(vec![app]);
    desk.caller = caller;
    desk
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

fn cursor(desk: &Desk, widget: u64) {
    let mut world = desk.fake.world();
    let id = world.apps[0].id(widget);
    world.apps[0].focus = Some(id);
}

fn ran(desk: &Desk) -> bool {
    !desk.record().is_empty()
}

/// Somebody who always says this, and what they were asked.
struct Says(Said, Mutex<Vec<Question>>);

impl Says {
    fn new(said: Said) -> Says {
        Says(said, Mutex::default())
    }

    fn asked(&self) -> Vec<Question> {
        self.1.lock().unwrap().clone()
    }
}

impl Ask for Says {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

fn act(desk: &Desk, person: &Says, steps: &Value) -> Outcome {
    desk.engine.act(&Call { person, ..desk.call() }, "App", steps)
}

/// What the person is asked when they say no to everything.
fn questions(desk: &Desk, steps: &Value) -> Vec<Question> {
    let person = Says::new(Said::No);
    act(desk, &person, steps);
    person.asked()
}

/// The rules that somebody makes who says "always" to all of this.
fn always(desk: &Desk, steps: &Value) -> Vec<Rule> {
    let person = Says::new(Said::Always);
    act(desk, &person, steps);
    person.asked().into_iter().filter_map(|q| q.always).collect()
}

fn click(target: &str) -> Value {
    json!([{"do": "click", "target": target}])
}

fn press(keys: &str) -> Value {
    json!([{"do": "press", "target": keys}])
}
