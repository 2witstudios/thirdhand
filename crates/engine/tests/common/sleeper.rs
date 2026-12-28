//! Someone who doesn't answer at first: a question to them rests.

use std::collections::VecDeque;
use std::sync::Mutex;

use engine::guard::{Ask, Question, Said};
use engine::rules::Caller;

pub type Meanwhile<'a> = Box<dyn Fn(bool) -> Said + Send + Sync + 'a>;

/// Someone who says these things, one after another, and to whom that happens while a question rests.
pub struct Sleeper<'a> {
    pub says: Mutex<VecDeque<Said>>,
    pub asked: Mutex<Vec<Question>>,
    pub meanwhile: Meanwhile<'a>,
    pub newest: Mutex<Option<Caller>>,
}

impl Ask for Sleeper<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.asked.lock().unwrap().push(question.clone());
        self.says.lock().unwrap().pop_front().unwrap_or(Said::No)
    }

    fn rests(&self, busy: bool, _: &dyn Fn() -> bool) -> Said {
        (self.meanwhile)(busy)
    }

    fn newest(&self) -> Option<Caller> {
        self.newest.lock().unwrap().take()
    }
}

pub fn sleeper<'a>(says: &[Said], meanwhile: impl Fn(bool) -> Said + Send + Sync + 'a) -> Sleeper<'a> {
    Sleeper {
        says: Mutex::new(says.iter().copied().collect()),
        asked: Mutex::default(),
        meanwhile: Box::new(meanwhile),
        newest: Mutex::default(),
    }
}

impl Sleeper<'_> {
    pub fn whats(&self) -> Vec<(String, bool)> {
        self.asked.lock().unwrap().iter().map(|q| (q.first.clone(), q.changed)).collect()
    }
}
