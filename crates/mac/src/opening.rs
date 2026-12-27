//! The apps that are being started behind the others, and for how long it is our doing if they come forward.

use engine::hands::{Moment, Ticket};
use engine::record::{SETTLES, STARTS, WAKES};

use crate::clock;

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
        self.up.map_or(self.asked + WAKES, |up| (up + SETTLES).max(self.asked + STARTS))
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

    /// It has come forward: by which permit, and until when that is our doing. Said once.
    pub(crate) fn came(&mut self, key: &str, now: Moment) -> Option<(Ticket, Moment)> {
        let n = self.0.iter().position(|o| o.key == key)?;
        let one = self.0.remove(n);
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
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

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
            assert_eq!((ticket, all.came("chrome", ms(400))), (Ticket(1), None), "said once");
            until
        };
        // Cold, it came after 3.96 s and had finished after 4.05 s.
        assert!(until(None) > ms(3960));
        assert_eq!(until(None), ms(0) + WAKES);
        assert_eq!(until(Some(4050)), ms(4550));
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
}
