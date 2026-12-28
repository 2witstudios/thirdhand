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
        assert_eq!(comes(&mut record, &mut all, again), Some(1), "again after {again} ms, still starting");
        assert_eq!(record.front().theirs, Some(1));
    }
}
