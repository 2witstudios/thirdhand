//! An engine on a desktop that isn't real, and a person who answers as told.
#![allow(dead_code, unreachable_pub, clippy::unwrap_used, clippy::panic)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use engine::guard::{Ask, Caller, Question, Said, Trust};
use engine::receipt::Receipt;
use engine::{Call, Engine, Limits, Outcome};
use hands::fake::{Fake, FakeApp};
use serde_json::{Value, json};

/// The person. Says no unless told otherwise, and remembers what was asked.
#[derive(Default)]
pub struct Person {
    pub yes: AtomicBool,
    pub asked: Mutex<Vec<Question>>,
}

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.asked.lock().unwrap().push(question.clone());
        if self.yes.load(Ordering::SeqCst) { Said::Once } else { Said::No }
    }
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
        Desk {
            fake,
            engine,
            person: Person::default(),
            caller: Caller { trust: Trust::Ask, ..Caller::default() },
        }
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
