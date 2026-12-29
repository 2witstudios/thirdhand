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
    let mut sight = Sight {
        windows: Vec::new(),
        tabs: Vec::new(),
        pages: Vec::new(),
        claim: None,
        looked: Some(at(0)),
        awake: up(0),
        wanted: None,
    };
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
    sight.shows(7, shop, at(10), LONG);
    sight.since(7, at(10), up(10));
    sight.since(8, at(10), up(10));
    sight.shows(8, other.clone(), at(100), LONG);
    sight.since(8, at(100), up(100));
    assert!(sight.looks(at(250), up(250), |window| window != 8));
    sight.heard(8, &other, [None; 2], at(1200));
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

/// Two that differ, of which nothing is asked: each a tab with a page of its own.
fn tabs() -> (Shown, Shown) {
    (tab(1, 11), tab(2, 12))
}

fn tab(tab: i32, page: i32) -> Shown {
    Shown { tab: Some(El::app(tab)), way: vec![El::app(100), El::app(page)] }
}

fn alone(page: i32) -> Shown {
    Shown { tab: None, ..tab(0, page) }
}

#[test]
fn another_tab_begins_anew_and_the_same_one_does_not() {
    let ((shop, other), mut sight) = (tabs(), began());
    sight.shows(7, shop.clone(), at(10), LONG);
    assert_eq!(sight.since(7, at(10), up(10)), at(10));
    sight.shows(7, shop, at(4000), LONG);
    (sight.looked, sight.awake) = (Some(at(4000)), up(4000));
    assert_eq!(sight.since(7, at(4000), up(4000)), at(10));
    sight.shows(7, other, at(5000), LONG);
    (sight.looked, sight.awake) = (Some(at(5000)), up(5000));
    assert_eq!(sight.since(7, at(5000), up(5000)), at(5000));
    // Its last tab but one was closed, and it shows none any more: that page has only just come too.
    sight.shows(7, alone(12), at(9000), LONG);
    (sight.looked, sight.awake) = (Some(at(9000)), up(9000));
    assert_eq!(sight.since(7, at(9000), up(9000)), at(9000));
}

#[test]
fn a_tab_that_they_left_and_came_back_to_begins_anew() {
    let ((shop, _), mut sight) = (tabs(), began());
    sight.shows(7, shop.clone(), at(10), LONG);
    assert_eq!(sight.since(7, at(10), up(10)), at(10));
    sight.heard(7, &shop, [Some(true); 2], at(250));
    assert_eq!(sight.since(7, at(300), up(300)), at(10));
    sight.heard(7, &shop, [Some(true), Some(false)], at(500));
    sight.shows(7, shop, at(900), LONG);
    assert_eq!(sight.since(7, at(900), up(900)), at(900));
}

#[test]
fn a_browser_that_does_not_say_which_tab_it_shows_is_not_known_for_long() {
    let ((shop, _), mut sight) = (tabs(), began());
    sight.shows(7, shop.clone(), at(10), LONG);
    sight.since(7, at(10), up(10));
    sight.heard(7, &shop, [None; 2], at(700));
    (sight.looked, sight.awake) = (Some(at(700)), up(700));
    assert_eq!(sight.since(7, at(700), up(700)), at(10));
    sight.heard(7, &shop, [None; 2], at(1200));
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
    let mut sight = began();
    sight.shows(7, alone(1), at(10), LONG);
    assert_eq!(sight.since(7, at(10), up(10)), at(10));
    sight.shows(7, alone(1), at(400), LONG);
    assert_eq!(sight.since(7, at(400), up(400)), at(10));
    sight.shows(7, alone(2), at(700), LONG);
    assert_eq!(sight.since(7, at(700), up(700)), at(700));
}

/// A link and then Back, in the same tab. A read may have seen the page in between, or only the thread that looks.
#[test]
fn a_page_that_they_left_and_came_back_to_begins_anew() {
    let mut sight = began();
    sight.shows(7, tab(1, 11), at(10), LONG);
    assert_eq!(sight.since(7, at(10), up(10)), at(10));
    sight.shows(7, tab(1, 12), at(300), LONG);
    assert_eq!(sight.since(7, at(300), up(300)), at(300));
    sight.shows(7, tab(1, 11), at(500), LONG);
    assert_eq!(sight.since(7, at(500), up(500)), at(500));
    // What is said of the one that was left says nothing of this one.
    sight.heard(7, &tab(1, 12), [Some(true), Some(false)], at(600));
    assert_eq!(sight.since(7, at(600), up(600)), at(500));
    sight.heard(7, &tab(1, 11), [Some(true), Some(false)], at(650));
    sight.shows(7, tab(1, 11), at(700), LONG);
    assert_eq!(sight.since(7, at(700), up(700)), at(700));
}

/// The person has touched nothing for a minute.
const STILL: Duration = Duration::from_secs(60);

/// In sight since 0, with the page 11 in the tab 1, and the agent clicks in it at 5000.
fn clicked() -> Sight {
    let mut sight = began();
    sight.shows(7, tab(1, 11), at(0), STILL);
    assert_eq!(sight.since(7, at(0), up(0)), at(0));
    (sight.looked, sight.awake) = (Some(at(5000)), up(5000));
    sight.steps(Some(7), at(5000));
    sight
}

fn since(sight: &mut Sight, ms: u64) -> Moment {
    (sight.looked, sight.awake) = (Some(at(ms)), up(ms));
    sight.since(7, at(ms), up(ms))
}

#[test]
fn a_page_that_comes_by_the_agents_step_is_not_waited_for() {
    let mut sight = clicked();
    sight.shows(7, tab(1, 12), at(5400), STILL);
    assert_eq!(since(&mut sight, 5400), at(0));
    // One step has one page. The next one comes by something else.
    sight.shows(7, tab(1, 13), at(5800), STILL);
    assert_eq!(since(&mut sight, 5800), at(5800));
    // The thread that looks may see first that the page is gone. Until a read has seen what has come, nothing is known.
    let mut sight = clicked();
    sight.heard(7, &tab(1, 11), [Some(true), Some(false)], at(5200));
    assert!(sight.windows.is_empty());
    assert_eq!(since(&mut sight, 5300), at(5300));
    sight.shows(7, tab(1, 12), at(5400), STILL);
    assert_eq!(since(&mut sight, 5400), at(0));
}

#[test]
fn a_page_that_was_shown_before_is_waited_for_whoever_brought_it_back() {
    let mut sight = clicked();
    sight.shows(7, tab(1, 12), at(5400), STILL);
    sight.steps(Some(7), at(6000));
    sight.shows(7, tab(1, 11), at(6100), STILL);
    assert_eq!(since(&mut sight, 6100), at(6100));
    // Nobody has read what was there in between.
    let mut sight = clicked();
    sight.heard(7, &tab(1, 11), [Some(true), Some(false)], at(5200));
    sight.shows(7, tab(1, 11), at(5400), STILL);
    assert_eq!(since(&mut sight, 5400), at(5400));
}

#[test]
fn what_may_not_be_the_agents_is_waited_for() {
    let waited = |does: &dyn Fn(&mut Sight), shown: Shown, ms: u64, idle: Duration| {
        let mut sight = clicked();
        does(&mut sight);
        sight.shows(7, shown, at(ms), idle);
        assert_eq!(since(&mut sight, ms), at(ms));
    };
    let nothing = |_: &mut Sight| {};
    // It came late, or in another tab.
    waited(&nothing, tab(1, 12), 7001, STILL);
    waited(&nothing, tab(2, 12), 5400, STILL);
    // The person has touched something since the step, or up to 2 s before it.
    waited(&nothing, tab(1, 12), 5400, Duration::from_millis(100));
    waited(&nothing, tab(1, 12), 5400, Duration::from_millis(2399));
    // The browser didn't say what it shows, the window was covered meanwhile, or nobody looked for a while.
    waited(&|s| s.heard(7, &tab(1, 11), [None; 2], at(5200)), tab(1, 12), 5400, STILL);
    waited(&|s| s.broke(7), tab(1, 12), 5400, STILL);
    waited(&|s| assert!(s.looks(at(5200), up(5200), |_| false)), tab(1, 12), 5400, STILL);
    waited(&|s| assert!(s.looks(at(6000), up(6000), |_| true)), tab(1, 12), 6100, STILL);
    // Another tab was there for a moment, as one that opens, signs them in and shuts itself.
    waited(&|s| s.heard(7, &tab(1, 11), [Some(false), Some(true)], at(5200)), tab(1, 12), 5400, STILL);
    waited(&|s| s.heard(7, &tab(1, 11), [Some(false); 2], at(5200)), tab(1, 12), 5400, STILL);
    // The step was in another window, or another step has come that leads nowhere.
    waited(&|s| s.steps(None, at(5100)), tab(1, 12), 5400, STILL);
    waited(&|s| s.steps(Some(8), at(5100)), tab(1, 12), 5400, STILL);
}

/// When the page of the window 7 is told, if there is a read each 0.1 s that goes by this as [`crate::drawn::Drawn`] does. `page`: which one is
/// there at this time. The browser answers nothing while it is `silent`.
fn told(page: impl Fn(u64) -> i32, silent: std::ops::Range<u64>) -> u64 {
    let (mut sight, mut young) = (began(), false);
    for ms in (0..20_000).step_by(50) {
        let (now, awake, there, answers) = (at(ms), up(ms), tab(1, page(ms)), !silent.contains(&ms));
        if ms % 250 == 0 {
            if let Some((_, shown, _)) = sight.tabs.first().cloned() {
                let is = if answers { [Some(true), Some(shown == there)] } else { [None; 2] };
                sight.heard(7, &shown, is, now);
            }
            assert!(sight.looks(now, awake, |_| true));
        }
        // The window can answer while the page doesn't, so the time can begin before the page is known.
        let since = sight.since(7, now, awake);
        if ms % 100 != 0 || !answers {
            continue;
        }
        if young && sight.waits(7, since, now) {
            continue;
        }
        sight.shows(7, there, now, Duration::ZERO);
        if now.since(sight.since(7, now, awake)) >= LONG {
            return ms;
        }
        young = true;
    }
    panic!("never told");
}

/// Safari said nothing for 1.5 s while its page was young, and the page was told 6 s later (macOS 26, run 52635853106).
#[test]
fn a_browser_that_was_silent_is_waited_for_once() {
    assert_eq!(told(|_| 11, 0..0), 3000);
    assert_eq!(told(|_| 11, 500..2000), 5000);
}

/// Whether it comes before the silence, in it, just after it or late in the wait.
#[test]
fn a_page_that_is_new_after_a_silence_still_has_all_its_time() {
    for came in (0..5000).step_by(50) {
        let told = told(|ms| if ms < came { 11 } else { 12 }, 500..2000);
        assert!(told >= came + 3000, "it came at {came} and was told at {told}");
    }
    assert_eq!(told(|ms| if ms < 1500 { 11 } else { 12 }, 500..2000), 5000);
}
