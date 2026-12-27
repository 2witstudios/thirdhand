//! How often the person is asked in four ordinary jobs: the first time, and once they have said "don't ask
//! again" wherever that can be said. `docs/guard.md` tells these numbers.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Question, Said};
use hands::fake::{FakeApp, apps};
use serde_json::Value;

type Steps = Vec<(&'static str, &'static str, &'static str)>;

/// Makes one of the apps, from a seed.
type MakeApp = fn(u64) -> FakeApp;

/// Says yes, and not to be asked again wherever that can be said.
struct Settles(Mutex<Vec<Question>>);

impl Ask for Settles {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.lock().unwrap().push(question.clone());
        Said::Always
    }
}

/// How often it asks.
fn asked(app: FakeApp, steps: &Steps, habits: &mut Vec<String>) -> usize {
    let mut desk = Desk::new(vec![app]);
    desk.caller.habits.clone_from(habits);
    let person = Settles(Mutex::default());
    let name = desk.fake.world().apps[0].app.name.clone();
    let steps: Value = steps.iter().map(|s| common::step(*s)).collect();
    let out = desk.engine.act(&Call { person: &person, ..desk.call() }, &name, &steps);
    assert!(!out.failed, "{}", out.text);
    let questions = person.0.into_inner().unwrap();
    habits.extend(questions.iter().filter_map(|q| q.habit.clone()));
    questions.len()
}

#[test]
fn questions_in_ordinary_jobs() {
    let form = vec![
        ("type", "Full name", "Ada Lovelace"),
        ("type", "Email", "ada@example.com"),
        ("choose", "Plan", "Team"),
        ("click", "Newsletter", ""),
        ("click", "Continue", ""),
        ("click", "Create customer", ""),
        ("wait", "Customer created", ""),
    ];
    let mut contacts = Vec::new();
    for (name, email) in
        [("Ana", "ana@example.com"), ("Ben", "ben@example.com"), ("Cleo", "cleo@example.com")]
    {
        contacts.extend([("type", "Name", name), ("type", "Email", email), ("click", "Add contact", "")]);
        contacts.push(("wait", "Added", ""));
    }
    // Only the first of these is new; the others say "Added" too.
    contacts.retain(|s| s.0 != "wait");
    let settings = vec![
        ("click", "Dark", ""),
        ("click", "Sounds", ""),
        ("type", "Alert volume", "80"),
        ("click", "Backup", ""),
        ("type", "Backups to keep", "7"),
        ("click", "Apply", ""),
    ];
    let mut orders = Vec::new();
    for row in ["1015", "1019", "1039", "1043"] {
        orders.extend([("click", row, ""), ("click", "Mark as shipped", "")]);
    }
    let orders: Steps = orders
        .into_iter()
        .map(|(verb, target, text)| match target {
            "1015" => (verb, "#1015 · Ana Silva · $134", text),
            "1019" => (verb, "#1019 · Ana Silva · $134", text),
            "1039" => (verb, "#1039 · Ana Silva · $134", text),
            "1043" => (verb, "#1043 · Ana Silva · $134", text),
            other => (verb, other, text),
        })
        .collect();
    let mut counts = Vec::new();
    let each: [(MakeApp, Steps); 4] =
        [(apps::form, form), (apps::contacts, contacts), (apps::settings, settings), (apps::orders, orders)];
    for (app, steps) in each {
        let mut habits = Vec::new();
        let first = asked(app(1), &steps, &mut habits);
        counts.push((steps.len(), first, asked(app(1), &steps, &mut habits)));
    }
    // Steps, questions the first time, questions the second time.
    assert_eq!(counts, [(7, 2, 0), (9, 1, 0), (6, 1, 0), (8, 1, 0)]);
}
