//! "Never ask me", as the person sets it by hand at this computer. `docs/questions.md`, part 7.

use std::sync::Mutex;

use asking::Why;
use engine::guard::{Ask, Question, Said};
use engine::hands::App;
use engine::rules::{Caller, Level};

use crate::host::Host;
use crate::phones::{Signs, lock};

/// How often the person had stopped everything as they turned it on: the next stop ends it for good.
#[derive(Default)]
pub(crate) struct Never(Mutex<Option<u64>>);

impl Host {
    /// Turns "Never ask me" on or off. For the person's own hand, in a window that no program can press. An error is for them
    /// to read.
    pub fn never_ask(&self, on: bool) -> Result<(), &'static str> {
        let times = self.stop.times();
        if on && self.is_stopped() {
            return Err("Agents are stopped. Let them go on first.");
        }
        *lock(&self.never.0) = on.then_some(times);
        Ok(())
    }

    /// Whether questions are answered with yes, without asking.
    pub fn never_asks(&self) -> bool {
        *lock(&self.never.0) == Some(self.stop.times())
    }
}

/// Says yes once to each question that comes while it is on, and leaves the others to whom they were for.
pub(crate) struct Unasked<'a> {
    pub(crate) host: &'a Host,
    pub(crate) signs: &'a dyn Signs,
    pub(crate) person: &'a dyn Ask,
}

impl Ask for Unasked<'_> {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        if !self.host.never_asks() {
            self.person.ask(question, over)
        } else if self.signs.locked() {
            Said::Unanswered(Why::Locked.words())
        } else {
            Said::Once
        }
    }

    fn newest(&self) -> Option<Caller> {
        self.person.newest()
    }

    fn settled(&self) {
        self.person.settled();
    }

    fn allows(&self, app: &App, level: Level, over: &dyn Fn() -> bool) -> Result<bool, String> {
        self.person.allows(app, level, over)
    }
}
