//! Who is in front: how it really is, and what the system reports of it.

use std::time::Duration;

use super::World;
use crate::{Moment, Ticket};

/// How long an app takes to notice that it is in front.
const NOTICES: Duration = Duration::from_millis(40);

impl World {
    /// What a system does: it reports each app that comes to the front, a while after.
    pub(super) fn report(&mut self) {
        loop {
            let last = self.changes.back().map_or(self.record.front().app, |(app, _)| *app);
            if self.front != last {
                self.changes.push_back((self.front, self.now));
                if self.lent.is_some_and(|(_, to)| self.front != Some(to)) {
                    self.returned();
                }
            }
            let late = Duration::from_millis(self.late_reports);
            let due = |(_, at): &&(_, Moment)| self.now.since(*at) >= late;
            let Some(&(app, _)) = self.changes.front().filter(due) else { return };
            self.changes.pop_front();
            match app {
                None => self.record.missed(self.now),
                // Bringing one back is a change too.
                Some(run) => {
                    if let Some(theirs) = self.record.came(run, self.now, self.idle()) {
                        self.bring_back(theirs);
                    }
                }
            }
        }
    }

    pub(super) fn take_front(&mut self, run: u64, ticket: Ticket, until: Moment) {
        self.report();
        if self.lent.is_none() {
            self.lent = Some((self.now, run));
        }
        self.record.borrowing(run, ticket);
        self.front = Some(run);
        self.came = self.now;
        self.pass_until(until, Duration::from_millis(5 + self.sluggish));
        self.arrives(run);
    }

    pub(super) fn noticed_front(&self, run: u64) -> bool {
        self.front == Some(run) && self.now.since(self.came) >= NOTICES
    }

    pub(super) fn give_back(&mut self) {
        self.report();
        match self.record.giving_back(self.now) {
            Some(theirs) => self.bring_back(theirs),
            // It was the person's all along.
            None if self.lent.is_some_and(|(_, to)| self.record.front().theirs == Some(to)) => {
                self.returned();
            }
            None => {}
        }
        self.report();
    }

    fn bring_back(&mut self, theirs: u64) {
        if self.clings > 0 {
            self.clings -= 1;
            return;
        }
        self.front = Some(theirs);
        if self.lent.is_some() {
            self.returned();
        }
    }

    fn returned(&mut self) {
        if let Some((since, _)) = self.lent.take() {
            self.borrowed.push((since, self.now.since(since)));
        }
    }
}
