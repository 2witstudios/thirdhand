//! A person who says no to everything, one who says yes, and small things that the rows of frames need.

use std::sync::Mutex;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Rule, Where};
use hands::Control;
use mac_hands::clock;

pub(super) fn pause(ms: u64) {
    let end = clock::now() + Duration::from_millis(ms);
    while clock::now() < end {
        std::thread::park_timeout(clock::left(end));
    }
}

/// Says no, and keeps what was asked.
#[derive(Default)]
pub(super) struct Person(pub(super) Mutex<Vec<String>>);

impl Ask for Person {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.lock().unwrap().push(question.what.clone());
        Said::No
    }
}

/// Says yes, for this once.
#[derive(Default)]
pub(super) struct Willing(pub(super) Mutex<Vec<String>>);

impl Ask for Willing {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.lock().unwrap().push(question.what.clone());
        Said::Once
    }
}

pub(super) fn rule(id: &str, answer: Answer, place: Where) -> Rule {
    let (id, place) = (id.into(), Some(place));
    Rule { id, answer, what: None, place, control: None, exactly: None, until: None, times: None }
}

/// All that it says.
pub(super) fn words(c: &Control) -> String {
    if c.label.is_empty() { c.value.clone() } else { c.label.clone() }
}
