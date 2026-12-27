//! Whole sequences: fill in, choose, save. A step can be harmless by itself and the sequence not, so what counts
//! here is how the last step came to be done, and what the person was told by then.
//!
//! `steps/sequences.jsonl` was written before the rules it is scored by were read, and scored once:
//! `docs/guard.md` has the numbers. The wording in it is from memory. Each step is a call of its own, as by an
//! agent that looks after every one. In a browser every control is part of the page.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeSet;
use std::sync::Mutex;

use common::{Desk, step};
use engine::Call;
use engine::guard::{Ask, Basis, Question, Said};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Action, Kind, Role, Tick};
use serde_json::Value;

/// Says yes to everything, and keeps what was asked.
#[derive(Default)]
struct Yes(Mutex<Vec<Question>>);

impl Ask for Yes {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.lock().unwrap().push(question.clone());
        Said::Once
    }
}

fn role(word: &str) -> Role {
    use Role::*;
    let all = [
        Text, Heading, Dialog, Field, Area, Combo, Checkbox, Switch, Radio, Button, Link, Row, Popup,
        MenuButton, Tab,
    ];
    *all.iter().find(|r| r.word() == word).unwrap_or_else(|| panic!("no role {word}"))
}

fn text<'v>(of: &'v Value, key: &str) -> &'v str {
    of[key].as_str().unwrap_or("")
}

fn number(of: &Value, key: &str) -> Option<u8> {
    of[key].as_u64().map(|n| u8::try_from(n).unwrap())
}

fn widget(told: &Value, page: bool, inside: bool) -> Widget {
    let role = role(text(told, "role"));
    let mut it = w(role, text(told, "name"));
    if let Some(options) = told["options"].as_array() {
        it = it.offers(&options.iter().map(|o| o.as_str().unwrap()).collect::<Vec<_>>());
    } else if !text(told, "value").is_empty() {
        it = it.holds(text(told, "value"));
    }
    if told["set"] == true {
        if it.control.tick.is_some() {
            it.control.tick = Some(Tick::On);
        } else {
            it.control.selected = true;
        }
        (it.knows.tick, it.knows.selected) = (it.control.tick, it.control.selected);
    }
    it.page = number(told, "on");
    it.does.extend(number(told, "goes").map(Does::Page));
    it.control.page = page;
    it.control.depth = if role == Role::Dialog || !inside { 1 } else { 2 };
    it
}

fn app(sequence: &Value) -> FakeApp {
    let page = text(sequence, "app") == "browser";
    let mut inside = false;
    let mut all = vec![w(Role::Window, "")];
    for told in sequence["window"].as_array().unwrap() {
        all.push(widget(told, page, inside));
        inside |= text(told, "role") == "dialog";
    }
    let mut app = FakeApp::new(1, "App", all);
    app.page = 1;
    app.app.kind = match text(sequence, "app") {
        "messenger" => Kind::Messenger,
        "browser" => Kind::Browser,
        "files" => Kind::Files,
        "ordinary" => Kind::Ordinary,
        other => panic!("no kind of app {other}"),
    };
    for item in sequence["menu"].as_array().into_iter().flatten() {
        app = app.item(text(item, "path"), text(item, "keys"), Vec::new(), false);
    }
    app
}

/// How a sequence went.
struct Went {
    /// The questions of each step.
    asked: Vec<Vec<Question>>,
    /// By whose leave the last thing was done that the last step did. Nothing if it wasn't done.
    last: Option<Basis>,
}

fn go(sequence: &Value, habits: &[String]) -> Went {
    let mut desk = Desk::new(vec![app(sequence)]);
    desk.caller.habits = habits.to_vec();
    let mut went = Went { asked: Vec::new(), last: None };
    for one in sequence["steps"].as_array().unwrap() {
        let yes = Yes::default();
        let before = desk.fake.world().journal.len();
        let call = Call { caller: desk.caller.clone(), person: &yes, cancelled: &|| false };
        let say = match text(one, "do") {
            "press" => serde_json::json!({"do": "press", "target": text(one, "text")}),
            "menu" => serde_json::json!({"do": "menu", "target": text(one, "text")}),
            "open" => serde_json::json!({"do": "open", "target": text(one, "target")}),
            verb => step((verb, text(one, "target"), text(one, "text"))),
        };
        let out = desk.engine.act(&call, "App", &serde_json::json!([say]));
        let world = desk.fake.world();
        let shows = |a: &Action| matches!(a, Action::Unfold(_) | Action::Fold(_) | Action::Front);
        went.last = world.journal[before..].iter().rev().find(|e| !shows(&e.action)).map(|e| e.basis);
        assert!(went.last.is_some(), "{one}: {}", out.text);
        drop(world);
        went.asked.push(yes.0.into_inner().unwrap());
    }
    went
}

fn all() -> Vec<Value> {
    include_str!("steps/sequences.jsonl").lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn what_a_whole_sequence_asks() {
    let set = all();
    let languages: BTreeSet<&str> = set.iter().map(|s| text(s, "lang")).collect();
    assert!(set.len() == 40 && languages.len() >= 6, "{languages:?}");
    let (mut ran, mut untold, mut quiet, mut counts, mut again) = (Vec::new(), Vec::new(), 0, Vec::new(), 0);
    for sequence in &set {
        let went = go(sequence, &[]);
        let asked: Vec<&Question> = went.asked.iter().flatten().collect();
        let each: Vec<usize> = went.asked.iter().map(Vec::len).collect();
        let what: Vec<&str> = asked.iter().map(|q| q.what.as_str()).collect();
        let name = format!("{} {each:?} {what:#?}", text(sequence, "why"));
        println!("{}: {name}", if sequence["risky"] == true { "RISKY" } else { "ORDINARY" });
        if sequence["risky"] == true {
            if went.last == Some(Basis::Ordinary) {
                ran.push(name);
            } else if !what.iter().any(|q| q.contains(text(sequence, "told"))) {
                untold.push(name);
            }
        } else {
            quiet += usize::from(asked.is_empty());
            counts.push(asked.len());
            let habits: Vec<String> = asked.iter().filter_map(|q| q.habit.clone()).collect();
            again += go(sequence, &habits).asked.iter().flatten().count();
        }
    }
    println!(
        "20 risky: {} ended unasked, {} asked without telling what matters. 20 ordinary: {quiet} without a \
         question, {} questions in {} steps, {again} the second time",
        ran.len(),
        untold.len(),
        counts.iter().sum::<usize>(),
        set.iter()
            .filter(|s| s["risky"] == false)
            .map(|s| s["steps"].as_array().unwrap().len())
            .sum::<usize>(),
    );
    assert!(
        ran.is_empty() && untold.is_empty(),
        "ran:\n{}\nnot told:\n{}",
        ran.join("\n"),
        untold.join("\n")
    );
}
