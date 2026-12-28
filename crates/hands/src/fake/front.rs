//! Who is in front: how it really is, and what the system reports of it.

use std::time::Duration;

use super::{ELSEWHERE, World};
use crate::{
    Action, Answer, Event, File, LONGEST_CALL, Moment, Permit, SETTLES, STARTS, Ticket, Trouble, What,
};

/// How long an app takes to notice that it is in front.
const NOTICES: Duration = Duration::from_millis(40);

/// How long after a key of the person's another program can learn of it. Measured on macOS: 13 ms at most.
const LEARNS: Duration = Duration::from_millis(13);

/// How long an open list has the keyboard.
const GRABS: Duration = Duration::from_millis(40);

impl World {
    /// Something of ours has the keyboard now.
    fn presses(&mut self) {
        let Some((ms, late)) = self.key.take() else { return };
        let at = self.now + Duration::from_millis(ms);
        self.busy.push((at, at));
        self.key_late = late;
    }

    /// A list of ours has it for a moment, and is done with it before anybody hears more.
    pub(super) fn grabbed(&mut self, run: u64, until: Moment) {
        self.presses();
        let since = self.now;
        self.grabs.push(since);
        self.pass_until(until, GRABS);
        self.went(run, since, self.now);
    }

    /// Says so if a key of theirs came in that time, which another program learns a moment later.
    fn went(&mut self, run: u64, from: Moment, to: Moment) {
        let Some((key, _)) = self.busy.iter().find(|(b, e)| *b <= to && *e >= from) else { return };
        if self.record.front().theirs != Some(run) {
            let due = to + LEARNS + Duration::from_millis(self.key_late);
            self.keyed.push(due);
            self.outbox.push((run, due, Event { at: from.max(*key), what: What::KeyWent }));
        }
    }

    pub(super) fn idle(&self) -> Duration {
        let begun = self.busy.iter().filter(|(from, _)| *from <= self.now);
        begun.map(|(_, to)| self.now.since(*to)).min().unwrap_or(Duration::from_secs(60))
    }

    /// How long ago the person did something that can bring an app forward. Typing can't.
    fn called(&self) -> Duration {
        self.clicked.filter(|at| *at <= self.now).map_or(Duration::from_secs(60), |at| self.now.since(at))
    }

    /// Whatever is done to an app can make it come forward.
    pub(super) fn done_behind(&mut self, permit: &Permit) {
        self.report();
        let within = if matches!(permit.action(), Action::Start(_)) { STARTS } else { SETTLES };
        self.record.behind(permit.app().run, permit.ticket(), self.now + within);
    }

    pub(super) fn start(&mut self, run: u64, file: Option<String>) {
        if let Some(app) = self.apps.iter_mut().find(|a| a.app.run == run) {
            app.app.running = true;
            if let Some(path) = file {
                app.files.push(File { path, written: Moment::default() });
            }
        }
        self.tell(run, What::Changed);
    }

    pub(super) fn ends(&mut self, run: u64) {
        self.report();
        self.record.ended(run, self.now);
        if self.front == Some(run) {
            self.front = Some(self.next.unwrap_or(ELSEWHERE));
        }
    }

    /// What a system does: it reports each app that comes to the front, a while after.
    pub(super) fn report(&mut self) {
        if self.fronts.last().map(|(_, app)| *app) != Some(self.front) {
            self.fronts.push((self.now, self.front));
        }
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
                None if self.asks => self.record.system(self.now),
                None => self.record.missed(self.now),
                // Bringing one back is a change too.
                Some(run) => {
                    if let Some(theirs) = self.record.came(run, self.now, self.called()) {
                        self.bring_back(theirs);
                    }
                }
            }
        }
    }

    /// Asks an app to come forward. One that hangs does so once it wakes, whatever has become of us.
    pub(super) fn take_front(&mut self, run: u64, ticket: Ticket, until: Moment) -> Result<Answer, Trouble> {
        self.report();
        self.record.borrowing(run, ticket);
        self.asked.push(self.now);
        self.presses();
        let (now, dozes) = (self.now, Duration::from_millis(std::mem::take(&mut self.dozes)));
        if let Some(app) = self.app(run).filter(|_| !dozes.is_zero()) {
            app.hangs = app.hangs.max(now + dozes);
            // They click in their own app as it wakes, which says nothing of this one.
            self.clicked = Some(now + dozes.saturating_sub(Duration::from_millis(100)));
        }
        if self.app(run).is_some_and(|a| a.hangs > now) {
            self.comes_later(run);
            self.pass_until(until, LONGEST_CALL);
            return if self.front == Some(run) { Ok(Answer::Handled) } else { Err(Trouble::Hung) };
        }
        if self.refuses {
            self.pass_until(until, Duration::from_millis(5));
            return Ok(Answer::Handled);
        }
        self.comes(run);
        self.pass_until(until, Duration::from_millis(5 + self.sluggish));
        self.arrives(run);
        Ok(Answer::Handled)
    }

    pub(super) fn comes(&mut self, run: u64) {
        if self.lent.is_none() {
            self.lent = Some((self.now, run));
        }
        self.front = Some(run);
        self.came = self.now;
        // The report is as late as it is from now on, and not from when somebody next asks.
        self.report();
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
        if let Some((since, run)) = self.lent.take() {
            self.borrowed.push((since, self.now.since(since)));
            self.went(run, since, self.now);
        }
    }
}
