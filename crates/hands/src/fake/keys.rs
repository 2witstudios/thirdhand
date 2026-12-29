//! The person's keys that come while something of ours has the keyboard, and when the platform says so.

use std::time::Duration;

use super::World;
use super::app::{Does, FakeApp};
use super::world::Work;
use crate::{Control, Event, Id, Moment, Role, What};

/// How long after a key of the person's another program can learn of it. Measured on macOS: 13 ms at most.
const LEARNS: Duration = Duration::from_millis(13);

/// How long an open list has the keyboard, if it is read and shut at once.
const GRABS: Duration = Duration::from_millis(40);

/// How long a list that was asked for can take to open.
const OPENS: Duration = Duration::from_secs(2);

/// How long a list takes to load its options once more.
const LOADS: Duration = Duration::from_millis(600);

/// What a list shows is numbered from here: its options, or that they are loading.
pub(super) const OPTIONS: u64 = 1_000_000;

/// Whether this is there only while a list is open. Its number alone could one day be a widget's.
pub fn of_a_list(c: &Control) -> bool {
    c.id.0 >= OPTIONS && (c.of.is_some() || c.role == Role::Text)
}

/// A list of ours that has the keyboard until it is closed.
#[derive(Clone, Copy, Debug)]
pub(super) struct Held {
    run: u64,
    list: Id,
    since: Moment,
    opened: bool,
}

impl World {
    /// Something of ours has the keyboard now.
    pub(super) fn presses(&mut self) {
        let Some((ms, late)) = self.key.take() else { return };
        let at = self.now + Duration::from_millis(ms);
        self.busy.push((at, at));
        self.key_late = late;
    }

    /// A list of ours takes it: for a moment, or until it is closed.
    pub(super) fn grabbed(&mut self, run: u64, list: Id, until: Moment) {
        self.presses();
        let since = self.now;
        self.grabs.push(since);
        if self.app(run).and_then(|a| a.find(list)).is_some_and(|w| w.keeps) {
            self.held = Some(Held { run, list, since, opened: false });
        } else {
            self.pass_until(until, GRABS);
            self.went(run, since);
        }
    }

    /// Says so if a key of theirs has come since then, which another program learns a moment later. Once for each time that
    /// something of ours has the keyboard.
    pub(super) fn went(&mut self, run: u64, since: Moment) {
        let came = |(from, to): &&(Moment, Moment)| *from <= self.now && *to >= since;
        let Some(at) = self.busy.iter().find(came).map(|(from, _)| since.max(*from)) else { return };
        let due = at + LEARNS + Duration::from_millis(self.key_late);
        if self.record.front().theirs != Some(run) && !self.keyed.contains(&due) {
            self.keyed.push(due);
            self.key_went(run, at, due);
        }
    }

    /// What is known already while something of ours still has the keyboard.
    pub(super) fn overhear(&mut self) {
        if let Some((since, run)) = self.lent {
            self.went(run, since);
        }
        let Some(mut held) = self.held else { return };
        self.went(held.run, held.since);
        let open = self.app(held.run).and_then(|a| a.find(held.list)).is_some_and(|w| w.open);
        held.opened |= open;
        let over = !open && (held.opened || self.now.since(held.since) > OPENS);
        self.held = (!over).then_some(held);
    }

    /// An app is about to end. Whose the keyboard was until now can't be told any more after that.
    pub(super) fn leaves(&mut self, run: u64) {
        self.overhear();
        self.held = self.held.filter(|held| held.run != run);
        if self.lent.is_some_and(|(_, to)| to == run) {
            self.returned();
        }
    }

    /// Closes a list, or has it load once more.
    pub(super) fn shut(&mut self, run: u64, list: Id) {
        let Some(w) = self.app(run).and_then(|a| a.find(list)) else { return };
        (w.open, w.empty) = (w.open && w.reloads, w.reloads);
        if w.open {
            self.put(LOADS, run, Work::Loaded(list));
        }
    }

    pub(super) fn loaded(&mut self, run: u64, list: Id) {
        if let Some(w) = self.app(run).and_then(|a| a.find(list)) {
            w.empty = false;
        }
        self.tell(run, What::Changed);
    }

    /// A key of the person's went to an app at that time, which is known only when it is `due`.
    pub fn key_went(&mut self, run: u64, at: Moment, due: Moment) {
        self.outbox.push((run, due, Event { at, what: What::KeyWent }));
    }
}

impl FakeApp {
    /// Does one thing, as [`effect`](Self::effect) does. A list goes when its control does.
    pub(super) fn undergo(&mut self, does: &Does, now: Moment) -> Vec<Does> {
        let (rest, page) = (self.effect(does, now), self.page);
        self.widgets.iter_mut().for_each(|w| w.open &= !w.hidden && w.page.is_none_or(|p| p == page));
        rest
    }
}
