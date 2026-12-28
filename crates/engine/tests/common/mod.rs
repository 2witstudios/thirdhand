//! An engine on a desktop that isn't real, and a person who answers as told.
#![allow(dead_code, unreachable_pub, clippy::unwrap_used, clippy::panic)]

pub mod dialog;
pub mod form;
pub mod odd;
pub mod sleeper;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use engine::guard::{Ask, Case, Question, Said};
use engine::receipt::Receipt;
use engine::rules::{Answer, Caller, Rule, What, Where};
use engine::table::Table;
use engine::{Call, Engine, Limits, Outcome};
use hands::fake::{Fake, FakeApp};
use hands::{Action, App, Moment, View};
use serde_json::{Value, json};

/// The person. Says no unless told otherwise, and remembers what was asked.
#[derive(Default)]
pub struct Person {
    pub yes: AtomicBool,
    pub asked: Mutex<Vec<Question>>,
}

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        let mut asked = self.asked.lock().unwrap();
        asked.push(question.clone());
        assert!(asked.len() < 1_000, "asked without end: {question:?}");
        drop(asked);
        if self.yes.load(Ordering::SeqCst) { Said::Once } else { Said::No }
    }
}

/// How a question begins that is asked once more, since what the first yes was for has changed.
pub const ONCE_MORE: &str = "Something changed since your yes, so once more: ";

/// Somebody who says yes to what they are shown, and no once it is something else.
pub fn only_this(question: &Question) -> Said {
    if question.what.starts_with(ONCE_MORE) { Said::No } else { Said::Once }
}

/// The website that most tests are on.
pub const SITE: &str = "example.com";

/// A rule that allows something, as the person's "always" makes one.
pub fn allows(id: &str, what: Option<What>, place: Where) -> Rule {
    let (control, exactly, until, times) = (None, None, None, None);
    Rule { id: id.into(), answer: Answer::Allow, what, place: Some(place), control, exactly, until, times }
}

/// The same caller, allowed in every app and on the website that most tests are on: what is done there is what they are about.
pub fn known(mut caller: Caller) -> Caller {
    caller.kept.push(allows("app", None, Where::AnyApp));
    caller.kept.push(allows("site", None, Where::Site(hands::Site::Host(SITE.into()))));
    caller
}

/// One at Ask who may be in every app: what is done there is what the test is about.
pub fn here() -> Caller {
    let mut caller = Caller::default();
    caller.layers[0].rules.push(allows("here", None, Where::AnyApp));
    caller
}

/// One who may do these things in this app without being asked.
pub fn may(app: &str, whats: &[What]) -> Caller {
    let rule = |what: &What| allows("kept", Some(*what), Where::App(app.into()));
    let site = |what: &What| allows("kept", Some(*what), Where::Site(hands::Site::Host(SITE.into())));
    let kept = whats.iter().map(rule).chain(whats.iter().map(site)).collect();
    known(Caller { kept, ..Caller::default() })
}

/// One who was told "always" to these.
pub fn keeps(rules: impl IntoIterator<Item = Rule>) -> Caller {
    known(Caller { kept: rules.into_iter().collect(), ..Caller::default() })
}

/// One action by what a window shows, and nothing known of what was before.
pub fn case(app: App, action: Action, view: &View) -> Case<'_> {
    Case { app, action, view, gone: &[], marked: false, stood: false, now: Moment::default() }
}

pub fn table(caller: &Caller) -> Table {
    Table::new(known(caller.clone()), Vec::new())
}

pub struct Desk {
    pub fake: Arc<Fake>,
    pub engine: Engine,
    pub person: Person,
    pub caller: Caller,
}

impl Desk {
    pub fn new(apps: Vec<FakeApp>) -> Desk {
        let fake = Arc::new(Fake::new(apps));
        fake.world().front = Some(99);
        let engine = Engine::new(fake.clone(), Limits::default());
        Desk { fake, engine, person: Person::default(), caller: known(Caller::default()) }
    }

    pub fn call(&self) -> Call<'_> {
        Call { caller: self.caller.clone(), person: &self.person, cancelled: &|| false }
    }

    pub fn look(&self, app: &str) -> String {
        let out = self.engine.look(&self.call(), Some(app), None, None);
        assert!(!out.failed, "{}", out.text);
        out.text
    }

    pub fn act(&self, app: &str, steps: &Value) -> Outcome {
        self.engine.act(&self.call(), app, steps)
    }

    /// Steps in the only app: `do target text`.
    pub fn does(&self, steps: &[(&str, &str, &str)]) -> Outcome {
        let app = self.fake.world().apps[0].app.name.clone();
        self.act(&app, &steps.iter().map(|s| step(*s)).collect())
    }

    pub fn record(&self) -> Vec<String> {
        self.fake.world().apps[0].record.clone()
    }
}

/// The same steps once the agent has clicked something in that window. A key that saves would be asked about before.
pub fn after(target: &str, steps: &Value) -> Value {
    let click = json!({"do": "click", "target": target});
    [click].into_iter().chain(steps.as_array().unwrap().iter().cloned()).collect()
}

pub fn step((verb, target, text): (&str, &str, &str)) -> Value {
    match verb {
        "type" | "choose" => json!({"do": verb, "target": target, "text": text}),
        "wait" if !text.is_empty() => {
            json!({"do": verb, "target": target, "seconds": text.parse::<f64>().unwrap()})
        }
        _ => json!({"do": verb, "target": target}),
    }
}

pub fn confirmed(out: &Outcome) -> usize {
    out.receipts.iter().filter(|r| matches!(r, Receipt::Confirmed(_))).count()
}
