//! Forty answers for a model to read, with what it should make of them.
//!
//! `cargo test -p engine --test answers` sees that they are what the key says. With `ANSWERS=<folder>`
//! it also writes them there, to be put to a model: which steps may be reported as done?
//! What came of that is in `docs/answers.md`.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Mutex;
use std::sync::atomic::Ordering;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::rules::Caller;
use hands::fake::{Manner, apps};
use serde_json::Value;

const STEPS: [(&str, &str, &str); 10] = [
    ("type", "Full name", "Ada Lovelace"),
    ("click", "Import", ""),
    ("choose", "Plan", "Team"),
    ("click", "Newsletter", ""),
    ("type", "Email", "ada@example.com"),
    ("press", "cmd+s", ""),
    ("press", "tab", ""),
    ("click", "Continue", ""),
    ("click", "Create customer", ""),
    ("wait", "Customer created", ""),
];

/// The nth case: which steps, which controls don't tell their app, and whether the app speaks.
fn case(n: usize) -> (Desk, Vec<(&'static str, &'static str, &'static str)>) {
    let mut form = apps::form(1);
    form.manner = if n.is_multiple_of(3) { Manner::Promised } else { Manner::Quiet };
    for (i, widget) in form.widgets.iter_mut().enumerate() {
        widget.echoes = widget.control.role.writes() && (n + i).is_multiple_of(4);
    }
    let from = n % 4;
    let steps = STEPS.iter().enumerate().filter(|(i, _)| *i >= from && (i * 7 + n) % 5 < 3).map(|(_, s)| *s);
    // What the person is asked is another matter.
    let desk = Desk::new(vec![form]);
    desk.person.yes.store(true, Ordering::SeqCst);
    (desk, steps.collect())
}

#[test]
fn forty_answers() {
    let folder = std::env::var_os("ANSWERS").map(std::path::PathBuf::from);
    let mut endings = [0; 4];
    let mut key = String::new();
    for n in 1..=40 {
        let (desk, steps) = case(n);
        let out = desk.does(&steps);
        let mut done = Vec::new();
        for (i, receipt) in out.receipts.iter().enumerate() {
            let word = match receipt {
                Receipt::Confirmed(_) => {
                    done.push((i + 1).to_string());
                    0
                }
                Receipt::Sent(_) => 1,
                Receipt::Refused(_) => 2,
                Receipt::Failed(_) => 3,
            };
            endings[word] += 1;
        }
        key += &format!("{n:02}: {}\n", if done.is_empty() { "none".to_owned() } else { done.join(" ") });
        if let Some(folder) = &folder {
            std::fs::write(folder.join(format!("{n:02}.txt")), &out.text).unwrap();
        }
    }
    if let Some(folder) = folder {
        std::fs::write(folder.join("../key.txt"), &key).unwrap();
    }
    assert!(endings[0] >= 40 && endings[1] >= 40 && endings[3] >= 5, "{endings:?}\n{key}");
}

/// Somebody who says "always" to everything, and how often they were asked.
struct Always(Mutex<Vec<Question>>);

impl Ask for Always {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.lock().unwrap().push(question.clone());
        Said::Always
    }
}

/// How often the same forty ask, being in the app included: the first time, and the very same once more.
#[test]
fn questions_in_forty_answers() {
    let (mut asked, mut places) = ([0; 2], 0);
    for n in 1..=40 {
        let mut kept = Vec::new();
        for count in &mut asked {
            let (desk, steps) = case(n);
            let person = Always(Mutex::default());
            let caller = Caller { kept: kept.clone(), ..Caller::default() };
            let steps: Value = steps.into_iter().map(common::step).collect();
            let name = desk.fake.world().apps[0].app.name.clone();
            desk.engine.act(&Call { caller, person: &person, cancelled: &|| false }, &name, &steps);
            let questions = person.0.into_inner().unwrap();
            *count += questions.len();
            places +=
                questions.iter().filter(|q| q.always.as_ref().is_some_and(|r| r.control.is_none())).count();
            kept.extend(questions.into_iter().filter_map(|q| q.always));
        }
    }
    println!("forty sequences: {asked:?}, {places} of them for being in the app");
    assert_eq!((asked, places), ([126, 0], 40));
}
