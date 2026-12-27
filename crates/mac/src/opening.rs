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
mod tests {
    use super::*;

    fn ms(n: u64) -> Moment {
        Moment(Duration::from_millis(n))
    }

    #[test]
    fn a_slow_start_is_ours_until_a_little_after_it_has_finished() {
        let until = |up: Option<u64>| {
            let mut all = Openings::new();
            all.asked("chrome", Ticket(1), ms(0));
            up.into_iter().for_each(|at| all.up("chrome", ms(at)));
            let (ticket, until) = all.came("chrome", ms(400)).unwrap();
            assert_eq!(ticket, Ticket(1));
            assert!(all.came("chrome", until).is_some());
            assert_eq!(all.came("chrome", Moment(until.0 + Duration::from_millis(1))), None);
            until
        };
        // Cold, it came after 3.96 s and had finished after 4.05 s.
        assert!(until(None) > ms(3960));
        assert_eq!(until(None), ms(0) + WAKES);
        assert_eq!(until(Some(4050)), ms(5550));
        // A document's window can come well after a quick start.
        assert_eq!(until(Some(300)), ms(0) + STARTS);
    }

    #[test]
    fn each_app_goes_by_its_own_name_and_its_last_start() {
        let mut all = Openings::new();
        all.asked("a", Ticket(1), ms(0));
        all.asked("b", Ticket(2), ms(0));
        all.up("a", ms(100));
        // Started again, it hasn't finished yet.
        all.asked("a", Ticket(3), ms(200));
        assert_eq!(all.came("a", ms(400)), Some((Ticket(3), ms(200) + WAKES)));
        assert_eq!(all.came("b", ms(400)), Some((Ticket(2), ms(0) + WAKES)));
        assert_eq!(all.came("c", ms(400)), None);
    }

    #[test]
    fn it_is_over_when_they_call_it_or_it_ends_or_never_started() {
        let mut all = Openings::new();
        all.asked("a", Ticket(1), ms(1_000));
        all.asked("b", Ticket(2), ms(1_000));
        all.over(Ticket(1));
        assert_eq!(all.came("a", ms(1_100)), None);
        // The one from before we asked, whose end is told late.
        all.ended("b", ms(9_000).0, ms(1_200));
        assert!(all.came("b", ms(1_300)).is_some());
        all.ended("b", ms(300).0, ms(1_400));
        assert_eq!(all.came("b", ms(1_500)), None);
    }

    /// As `front::note` tells the record of an app that has come forward.
    fn comes(record: &mut engine::record::FrontRecord, all: &mut Openings, at: u64) -> Option<u64> {
        if let Some((ticket, until)) = all.came("chrome", ms(at)) {
            record.behind(2, ticket, until);
        }
        record.came(2, ms(at), Duration::MAX)
    }

    /// Nobody has touched anything. It comes, the front goes back, and it comes once more before it has finished.
    #[test]
    fn one_that_comes_twice_while_it_starts_goes_back_twice() {
        for again in [1_300, 1_700, 3_000] {
            let (mut record, mut all) = (engine::record::FrontRecord::default(), Openings::new());
            assert_eq!(record.came(1, ms(0), Duration::MAX), None);
            all.asked("chrome", Ticket(1), ms(100));
            assert_eq!(comes(&mut record, &mut all, 1_000), Some(1), "the first time");
            assert_eq!(record.came(1, ms(1_050), Duration::MAX), None);
            assert_eq!(
                comes(&mut record, &mut all, again),
                Some(1),
                "again after {again} ms, still starting"
            );
            assert_eq!(record.front().theirs, Some(1));
        }
    }
}
