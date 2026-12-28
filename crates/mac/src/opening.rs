//! The apps that are being started behind the others, and for how long it is our doing if they come forward.

use std::time::Duration;

use engine::hands::{Moment, Ticket};
use engine::record::{STARTS, WAKES};

use crate::{clock, quirks};

/// One that isn't running yet, so it is known by the name the system has for it.
struct Opening {
    key: String,
    ticket: Ticket,
    asked: Moment,
    /// When macOS said that it has finished starting.
    up: Option<Moment>,
}

impl Opening {
    /// Until when it comes by our doing. How long an app takes to start says nothing about that: Chrome came after up to 4 s, and
    /// each time before macOS said that it had finished (16 of 16, `docs/mac.md`). One that never finishes isn't ours for ever.
    fn until(&self) -> Moment {
        self.up.map_or(self.asked + WAKES, |up| (up + quirks::COMES_AGAIN).max(self.asked + STARTS))
    }
}

/// Several agents can each start one.
pub(crate) struct Openings(Vec<Opening>);

impl Openings {
    pub(crate) const fn new() -> Openings {
        Openings(Vec::new())
    }

    /// This one is about to be started.
    pub(crate) fn asked(&mut self, key: &str, ticket: Ticket, now: Moment) {
        self.0.retain(|o| o.key != key && now <= o.until());
        self.0.push(Opening { key: key.to_owned(), ticket, asked: now, up: None });
    }

    /// macOS says that it has finished starting.
    pub(crate) fn up(&mut self, key: &str, at: Moment) {
        self.0.iter_mut().filter(|o| o.key == key && o.up.is_none()).for_each(|o| o.up = Some(at));
    }

    /// Whether one is still ours.
    pub(crate) fn any(&self, now: Moment) -> bool {
        self.0.iter().any(|o| now <= o.until())
    }

    /// It has come forward: by which permit, and until when that is our doing. It can come more than once while it starts.
    pub(crate) fn came(&mut self, key: &str, now: Moment) -> Option<(Ticket, Moment)> {
        self.0.retain(|o| now <= o.until());
        let one = self.0.iter().find(|o| o.key == key)?;
        let up = one.up.map(|up| now.since(up));
        clock::trace(&format!(
            "a started app came forward after {:?}, and {}",
            now.since(one.asked),
            up.map_or("hasn't finished starting".to_owned(), |up| format!(
                "{up:?} after it had finished starting"
            ))
        ));
        Some((one.ticket, one.until()))
    }

    /// macOS didn't start it, or the person has called it, so what it does from here on isn't our doing.
    pub(crate) fn over(&mut self, ticket: Ticket) {
        self.0.retain(|o| o.ticket != ticket);
    }

    /// One of this name has ended, after so long. One that ran before we asked says nothing about the one we started.
    pub(crate) fn ended(&mut self, key: &str, lived: Duration, now: Moment) {
        self.0.retain(|o| o.key != key || now.since(o.asked) < lived);
    }
}

#[cfg(test)]
#[path = "../tests/unit/opening.rs"]
mod tests;
