//! Since when a window counts as in sight.

use super::*;

fn at(ms: u64) -> Moment {
    Moment::default() + Duration::from_millis(ms)
}

fn began() -> Sight {
    let mut sight = Sight { windows: Vec::new(), looked: Some(at(0)), wanted: None };
    assert_eq!(sight.since(7, at(0)), at(0));
    sight
}

#[test]
fn one_that_stays_in_sight_is_waited_for_once() {
    let mut sight = began();
    for n in 1..200 {
        assert!(sight.looks(at(n * 250), |_| true));
        assert_eq!(sight.since(7, at(n * 250)), at(0));
    }
}

#[test]
fn one_that_was_covered_in_between_begins_anew() {
    let mut sight = began();
    assert!(sight.looks(at(250), |window| window != 7));
    assert!(sight.looks(at(500), |_| true));
    assert_eq!(sight.since(7, at(600)), at(600));
}

#[test]
fn after_a_pause_nobody_knows() {
    let mut sight = began();
    assert!(sight.looks(at(1250), |_| true));
    assert_eq!(sight.since(7, at(1300)), at(1300));
}

#[test]
fn it_ends_once_nobody_asks() {
    let mut sight = began();
    assert!((1..=240).all(|n| sight.looks(at(n * 250), |_| true)));
    assert!(!sight.looks(at(60_250), |_| true) && sight.looked.is_none());
}
