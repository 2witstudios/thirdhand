//! Since when a window counts as in sight.

use super::*;

fn at(ms: u64) -> Moment {
    Moment::default() + Duration::from_millis(ms)
}

/// The clock that goes on in a sleep.
fn up(ms: u64) -> Option<Duration> {
    Some(Duration::from_millis(ms))
}

fn began() -> Sight {
    let mut sight =
        Sight { windows: Vec::new(), tabs: Vec::new(), looked: Some(at(0)), awake: up(0), wanted: None };
    assert_eq!(sight.since(7, at(0), up(0)), at(0));
    sight
}

#[test]
fn one_that_stays_in_sight_is_waited_for_once() {
    let mut sight = began();
    for n in 1..200 {
        assert!(sight.looks(at(n * 250), up(n * 250), |_| true));
        assert_eq!(sight.since(7, at(n * 250), up(n * 250)), at(0));
    }
}

#[test]
fn one_that_was_covered_in_between_begins_anew() {
    let mut sight = began();
    assert!(sight.looks(at(250), up(250), |window| window != 7));
    assert!(sight.looks(at(500), up(500), |_| true));
    assert_eq!(sight.since(7, at(600), up(600)), at(600));
}

#[test]
fn after_a_pause_nobody_knows() {
    let mut sight = began();
    assert!(sight.looks(at(1250), up(1250), |_| true));
    assert_eq!(sight.since(7, at(1300), up(1300)), at(1300));
}

/// The computer is busy, and whoever looks hasn't come to it: a window could have been covered and be back.
#[test]
fn one_that_was_not_looked_at_lately_is_not_vouched_for() {
    let mut sight = began();
    assert!(sight.looks(at(250), up(250), |_| true));
    assert_eq!(sight.since(7, at(1000), up(1000)), at(0));
    assert_eq!(sight.since(7, at(3300), up(3300)), at(3300));
    assert!(sight.looks(at(3400), up(3400), |_| true));
    assert_eq!(sight.since(7, at(3500), up(3500)), at(3500));
}

#[test]
fn one_window_does_not_set_another_back() {
    let ((shop, other), mut sight) = (tabs(), began());
    sight.shows(7, Shown::Tab(shop), at(10));
    sight.since(7, at(10), up(10));
    sight.since(8, at(10), up(10));
    sight.shows(8, Shown::Tab(other.clone()), at(100));
    sight.since(8, at(100), up(100));
    assert!(sight.looks(at(250), up(250), |window| window != 8));
    sight.heard(8, &other, None, at(1200));
    sight.broke(8);
    assert_eq!(sight.looked, Some(at(250)));
    assert!(sight.looks(at(500), up(500), |_| true));
    assert_eq!((sight.since(7, at(600), up(600)), sight.since(8, at(600), up(600))), (at(10), at(600)));
}

#[test]
fn it_ends_once_nobody_asks() {
    let mut sight = began();
    assert!((1..=240).all(|n| sight.looks(at(n * 250), up(n * 250), |_| true)));
    assert!(!sight.looks(at(60_250), up(60_250), |_| true) && sight.looked.is_none());
}

/// Two things that differ, of which nothing is asked.
fn tabs() -> (El, El) {
    (El::app(1), El::app(2))
}

#[test]
fn another_tab_begins_anew_and_the_same_one_does_not() {
    let ((shop, other), mut sight) = (tabs(), began());
    sight.shows(7, Shown::Tab(shop.clone()), at(10));
    assert_eq!(sight.since(7, at(10), up(10)), at(10));
    sight.shows(7, Shown::Tab(shop), at(4000));
    (sight.looked, sight.awake) = (Some(at(4000)), up(4000));
    assert_eq!(sight.since(7, at(4000), up(4000)), at(10));
    sight.shows(7, Shown::Tab(other), at(5000));
    (sight.looked, sight.awake) = (Some(at(5000)), up(5000));
    assert_eq!(sight.since(7, at(5000), up(5000)), at(5000));
    // Its last tab but one was closed, and it shows none any more: that page has only just come too.
    sight.shows(7, Shown::One, at(9000));
    (sight.looked, sight.awake) = (Some(at(9000)), up(9000));
    assert_eq!(sight.since(7, at(9000), up(9000)), at(9000));
}

#[test]
fn a_tab_that_they_left_and_came_back_to_begins_anew() {
    let ((shop, _), mut sight) = (tabs(), began());
    sight.shows(7, Shown::Tab(shop.clone()), at(10));
    assert_eq!(sight.since(7, at(10), up(10)), at(10));
    sight.heard(7, &shop, Some(true), at(250));
    assert_eq!(sight.since(7, at(300), up(300)), at(10));
    sight.heard(7, &shop, Some(false), at(500));
    sight.shows(7, Shown::Tab(shop), at(900));
    assert_eq!(sight.since(7, at(900), up(900)), at(900));
}

#[test]
fn a_browser_that_does_not_say_which_tab_it_shows_is_not_known_for_long() {
    let ((shop, _), mut sight) = (tabs(), began());
    sight.shows(7, Shown::Tab(shop.clone()), at(10));
    sight.since(7, at(10), up(10));
    sight.heard(7, &shop, None, at(700));
    (sight.looked, sight.awake) = (Some(at(700)), up(700));
    assert_eq!(sight.since(7, at(700), up(700)), at(10));
    sight.heard(7, &shop, None, at(1200));
    (sight.looked, sight.awake) = (Some(at(1200)), up(1200));
    assert_eq!(sight.since(7, at(1200), up(1200)), at(1200));
}

/// The other clock stands still in a sleep, and by that alone a window would have been in sight all the while.
#[test]
fn a_sleep_begins_anew() {
    let mut sight = began();
    assert!(sight.looks(at(250), up(250), |_| true));
    // Before the first look after it, and then too.
    assert_eq!(sight.since(7, at(300), up(60_300)), at(300));
    assert!(sight.looks(at(500), up(60_500), |_| true));
    assert_eq!(sight.since(7, at(3400), up(63_400)), at(3400));
    let mut sight = began();
    assert!(sight.looks(at(250), None, |_| true));
    assert_eq!(sight.since(7, at(300), up(300)), at(300));
}

#[test]
fn a_window_that_shows_no_tabs_goes_by_its_page() {
    let ((shop, other), mut sight) = (tabs(), began());
    sight.shows(7, Shown::Page(shop.clone()), at(10));
    assert_eq!(sight.since(7, at(10), up(10)), at(10));
    sight.shows(7, Shown::Page(shop), at(400));
    assert_eq!(sight.since(7, at(400), up(400)), at(10));
    sight.shows(7, Shown::Page(other), at(700));
    assert_eq!(sight.since(7, at(700), up(700)), at(700));
}
