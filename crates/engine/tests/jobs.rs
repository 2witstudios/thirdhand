//! How often the person is asked in four ordinary jobs: the first time, and once they have said "don't ask
//! again" wherever that can be said. `docs/guard.md` tells these numbers.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::Rule;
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
fn asked(app: FakeApp, steps: &Steps, kept: &mut Vec<Rule>) -> usize {
    let mut desk = Desk::new(vec![app]);
    desk.caller.kept.extend(kept.iter().cloned());
    let person = Settles(Mutex::default());
    let name = desk.fake.world().apps[0].app.name.clone();
    let steps: Value = steps.iter().map(|s| common::step(*s)).collect();
    let out = desk.engine.act(&Call { person: &person, ..desk.call() }, &name, &steps);
    assert!(!out.failed, "{}", out.text);
    let questions = person.0.into_inner().unwrap();
    kept.extend(questions.iter().filter_map(|q| q.always.clone()));
    questions.len()
}

type Step = (&'static str, &'static str, &'static str);

fn form([name, email, plan]: [&'static str; 3]) -> Steps {
    vec![
        ("type", "Full name", name),
        ("type", "Email", email),
        ("choose", "Plan", plan),
        ("click", "Newsletter", ""),
        ("click", "Continue", ""),
        ("click", "Create customer", ""),
        ("wait", "Customer created", ""),
    ]
}

fn contacts(people: [[&'static str; 2]; 3]) -> Steps {
    let add = |[name, email]: [&'static str; 2]| -> [Step; 3] {
        [("type", "Name", name), ("type", "Email", email), ("click", "Add contact", "")]
    };
    people.into_iter().flat_map(add).collect()
}

fn settings([look, volume, keep]: [&'static str; 3]) -> Steps {
    vec![
        ("click", look, ""),
        ("click", "Sounds", ""),
        ("type", "Alert volume", volume),
        ("click", "Backup", ""),
        ("type", "Backups to keep", keep),
        ("click", "Apply", ""),
    ]
}

fn orders(rows: [&'static str; 4]) -> Steps {
    rows.into_iter().flat_map(|row| [("click", row, ""), ("click", "Mark as shipped", "")]).collect()
}

#[test]
fn questions_in_ordinary_jobs() {
    let each: [(MakeApp, Steps, Steps); 4] = [
        (
            apps::form,
            form(["Ada Lovelace", "ada@example.com", "Team"]),
            form(["Eve Moss", "eve@example.com", "Free"]),
        ),
        (
            apps::contacts,
            contacts([["Ana", "ana@example.com"], ["Ben", "ben@example.com"], ["Cleo", "cleo@example.com"]]),
            contacts([["Dan", "dan@example.com"], ["Eve", "eve@example.com"], ["Finn", "finn@example.com"]]),
        ),
        (apps::settings, settings(["Dark", "80", "7"]), settings(["Light", "20", "5"])),
        (
            apps::orders,
            orders([
                "#1015 · Ana Silva · $134",
                "#1019 · Ana Silva · $134",
                "#1039 · Ana Silva · $134",
                "#1043 · Ana Silva · $134",
            ]),
            orders([
                "#1002 · Ana Silva · $134",
                "#1004 · Ana Silva · $134",
                "#1006 · Ana Silva · $134",
                "#1008 · Ana Silva · $134",
            ]),
        ),
    ];
    let counts = each.map(|(app, steps, others)| {
        let mut habits = Vec::new();
        let first = asked(app(1), &steps, &mut habits);
        let again = asked(app(1), &steps, &mut habits);
        (steps.len(), first, again, asked(app(1), &others, &mut habits))
    });
    // Steps, then questions the first time, for the very same once more, and for other people and orders.
    // What is filled in, chosen or selected is part of what is remembered, and what the window says.
    assert_eq!(counts, [(7, 4, 0, 4), (9, 3, 0, 3), (6, 1, 0, 1), (8, 5, 0, 5)]);
}
