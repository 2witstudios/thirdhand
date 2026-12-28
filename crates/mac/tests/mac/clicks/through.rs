//! The same clicks through the engine, which has the front for less time than these tests take, and counts it.

use std::collections::BTreeMap;
use std::sync::Arc;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits, Outcome};
use hands::{Action, App};
use mac_hands::Mac;
use serde_json::json;

use super::super::{act, named};
use super::{book, hits, pause, read};

struct Nobody;

impl Ask for Nobody {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        panic!("asked: {}", question.what)
    }
}

/// How often each is done. More when it is measured.
pub(super) fn times() -> usize {
    std::env::var("THIRDHAND_TIMES").map_or(2, |n| n.parse().unwrap())
}

/// What came of one kind of click.
#[derive(Default)]
struct Count {
    clicked: usize,
    /// Those that hit what lies over it.
    wrong: u32,
    lendings: Vec<usize>,
    took: Vec<u128>,
    /// What the receipts said, each with how often.
    said: BTreeMap<String, usize>,
}

impl Count {
    fn add(&mut self, out: &Outcome, clicked: bool, wrong: u32) {
        self.clicked += usize::from(clicked);
        self.wrong += wrong;
        self.lendings.push(out.borrowed.len());
        self.took.extend(out.borrowed.iter().map(|b| b.took.as_millis()));
        let said = format!("{:?}", out.receipts.last());
        // Without its times and numbers it is the same each time.
        let said: String = said.chars().filter(|c| !c.is_ascii_digit()).take(170).collect();
        *self.said.entry(said).or_default() += 1;
    }

    fn tell(&mut self, name: &str) {
        self.took.sort_unstable();
        let (n, took) = (self.lendings.len(), &self.took);
        let lent: Vec<_> = (0..=3).map(|k| self.lendings.iter().filter(|l| **l == k).count()).collect();
        println!(
            "THROUGH {name}: clicked {} of {n}, {} on what lies over it; lent 0, 1, 2, 3 times: {lent:?}; the front away for {:?} ms in the middle, {:?} at most",
            self.clicked,
            self.wrong,
            took.get(took.len() / 2),
            took.last()
        );
        self.said.iter().for_each(|(said, n)| println!("       {n} times {said}"));
    }
}

fn click(engine: &Engine, name: &str) -> Outcome {
    let call = Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false };
    engine.act(&call, "Google Chrome", &json!([{"do": "click", "target": name}]))
}

/// What nothing lies over is clicked.
pub(in super::super) fn plain(mac: &Mac, app: &App) {
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let mut failed = Vec::new();
    for name in ["Shadow button", "Shadow tick", "Row button", "Own"] {
        let mut count = Count::default();
        for n in 0..times() {
            let before = read(mac, app);
            // The one that is on isn't clicked again.
            let radio = ["Own two", "Own one"][n % 2];
            let out = click(&engine, if name == "Own" { radio } else { name });
            pause(200);
            let after = read(mac, app);
            count.add(&out, book(&after).0 > book(&before).0, hits(&after) - hits(&before));
        }
        count.tell(name);
        if count.clicked < times() || count.wrong > 0 {
            failed.push(name);
        }
    }
    assert!(failed.is_empty(), "through the engine: {failed:?}");
}

/// The page lays something over the button as its window comes to the front.
pub(in super::super) fn covered(mac: &Mac, app: &App) {
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    for name in ["Cover on focus", "Cover and busy"] {
        let mut count = Count::default();
        for _ in 0..times() {
            let view = read(mac, app);
            act(mac, app, &view, Action::Press(named(&view, name).unwrap())).unwrap();
            let before = read(mac, app);
            let out = click(&engine, "Shadow button");
            pause(500);
            let after = read(mac, app);
            count.add(&out, book(&after).0 > book(&before).0, hits(&after) - hits(&before));
        }
        count.tell(name);
        // One that is busy as well can't say it in time: known, and in docs/mac.md.
        assert!(name != "Cover on focus" || (count.wrong, count.clicked) == (0, 0), "{name}");
    }
}
