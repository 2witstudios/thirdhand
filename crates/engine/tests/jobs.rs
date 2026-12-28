//! How often the person is asked in four ordinary jobs, when they say "always" or "for this job" wherever that can
//! be said. `docs/guard.md` tells these numbers.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Rule};
use hands::fake::{FakeApp, apps};
use serde_json::Value;

type Steps = Vec<(&'static str, &'static str, &'static str)>;

/// Makes one of the apps, from a seed.
type MakeApp = fn(u64) -> FakeApp;

/// Says the same to every question.
struct Settles(Said, Mutex<Vec<Question>>);

impl Ask for Settles {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

/// How often it asks. A new app each time, by the same engine.
fn asked(desk: &mut Desk, said: Said, app: FakeApp, steps: &Steps, kept: &mut Vec<Rule>) -> usize {
    desk.fake.world().apps = vec![app];
    desk.caller.kept.extend(kept.iter().cloned());
    let person = Settles(said, Mutex::default());
    let name = desk.fake.world().apps[0].app.name.clone();
    let steps: Value = steps.iter().map(|s| common::step(*s)).collect();
    let out = desk.engine.act(&Call { person: &person, ..desk.call() }, &name, &steps);
    assert!(!out.failed, "{}", out.text);
    let questions = person.1.into_inner().unwrap();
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

/// The same orders without a price.
fn unpriced(run: u64) -> FakeApp {
    let mut app = apps::orders(run);
    app.widgets.iter_mut().for_each(|w| w.control.label = w.control.label.replace(" · $134", ""));
    app
}

#[test]
fn questions_in_ordinary_jobs() {
    let each: [(MakeApp, Steps, Steps); 5] = [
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
        (
            unpriced,
            orders(["#1015 · Ana Silva", "#1019 · Ana Silva", "#1039 · Ana Silva", "#1043 · Ana Silva"]),
            orders(["#1002 · Ana Silva", "#1004 · Ana Silva", "#1006 · Ana Silva", "#1008 · Ana Silva"]),
        ),
    ];
    // Steps, then questions the first time, for the very same once more, and for other people and orders.
    let counts = |said: Said, places: bool| {
        each.clone().map(|(app, steps, others)| {
            let (mut desk, mut rules) = (Desk::new(vec![app(1)]), Vec::new());
            // Nothing was said of the app yet, or it was allowed before.
            desk.caller = if places { Caller::default() } else { desk.caller };
            desk.caller.job = Some("job".into());
            let mut asked = |run: u64, steps: &Steps| asked(&mut desk, said, app(run), steps, &mut rules);
            (steps.len(), asked(1, &steps), asked(2, &steps), asked(3, &others))
        })
    };
    // What is filled in, chosen or selected is part of an "always", and what the window says.
    // The window with the orders says more than a question can tell, so there is no "always" for what is done in it.
    // Each of them has a price, and money is asked about each time. Without one, "for this job" holds there too.
    assert_eq!(
        counts(Said::Always, false),
        [(7, 4, 0, 4), (9, 3, 0, 3), (6, 1, 0, 1), (8, 5, 5, 5), (8, 5, 5, 5)]
    );
    assert_eq!(
        counts(Said::Job, false),
        [(7, 4, 0, 1), (9, 1, 0, 0), (6, 1, 0, 0), (8, 5, 5, 5), (8, 2, 0, 1)]
    );
    // With the question for being in the app at all.
    assert_eq!(
        counts(Said::Always, true),
        [(7, 5, 0, 4), (9, 4, 0, 3), (6, 2, 0, 1), (8, 6, 5, 5), (8, 6, 5, 5)]
    );
    assert_eq!(
        counts(Said::Job, true),
        [(7, 5, 0, 1), (9, 2, 0, 0), (6, 2, 0, 0), (8, 6, 5, 5), (8, 3, 0, 1)]
    );
}
