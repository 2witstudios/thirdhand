//! Which page a window for files is for. A wrong one gets the person's file, so wherever it could be another it isn't known.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use engine::view::Asked;
use hands::fake::w;
use hands::{Action, Chord, Control, Moment, Place, Role};

const A: &str = "https://example.com/";
const B: &str = "https://evil.example.net/";

/// How long before a window for files something on another page still counts.
const COMES: Duration = Duration::from_secs(10);

fn on(address: &str) -> Control {
    let mut button = w(Role::Button, "Photo").control;
    button.place = Place::page(address, None);
    button
}

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

/// These were done at these times, and then a window came at the last one.
fn page(steps: &[(Action, u64)], theirs: bool, came: u64) -> Option<Place> {
    let mut asked = Asked::new(COMES);
    for (action, when) in steps {
        asked.before(action, at(*when));
        asked.after(action);
    }
    asked.seen(&[1], |_| true, |_| theirs, at(came));
    asked.by(&1)
}

#[test]
fn it_is_the_page_that_was_pressed_unless_it_could_be_another() {
    let a = Some(Place::page(A, None));
    let press = |address| Action::Press(on(address));
    let key = |at| Action::Keys(Chord::parse("return").unwrap(), at);
    let tab = Action::Press(w(Role::Tab, "Shop").control);
    let cases = [
        ("pressed", vec![(press(A), 0)], false, 100, a.clone()),
        ("too long ago", vec![(press(A), 0)], false, 5_000, None),
        ("the person was at it", vec![(press(A), 0)], true, 100, None),
        ("another page just before", vec![(press(B), 0), (press(A), 3_000)], false, 3_100, None),
        ("another that asked at its last moment", vec![(press(B), 0), (press(A), 5_100)], false, 5_600, None),
        ("that was long before", vec![(press(B), 0), (press(A), 10_000)], false, 10_100, a.clone()),
        ("the same page before", vec![(press(A), 0), (press(A), 3_000)], false, 3_100, a.clone()),
        ("a key to another page", vec![(key(Some(on(B))), 0), (press(A), 3_000)], false, 3_100, None),
        ("a key to who knows what", vec![(key(None), 0), (press(A), 3_000)], false, 3_100, None),
        ("the browser's own tab", vec![(tab, 0), (press(A), 3_000)], false, 3_100, a),
        ("nothing pressed last", vec![(press(A), 0), (key(Some(on(A))), 50)], false, 100, None),
    ];
    for (name, steps, theirs, came, is) in cases {
        assert_eq!(page(&steps, theirs, came), is, "{name}");
    }
}

#[test]
fn what_was_not_done_and_two_windows_at_once_bring_none() {
    let press = Action::Press(on(A));
    let mut asked = Asked::new(COMES);
    asked.before(&press, at(0));
    asked.seen(&[1], |_| true, |_| false, at(100));
    assert_eq!(asked.by(&1), None);
    asked.before(&press, at(200));
    asked.after(&press);
    asked.seen(&[1, 2, 3], |_| true, |_| false, at(300));
    assert_eq!((asked.by(&2), asked.by(&3)), (None, None));
    // Nor does one that comes later get what they were for.
    asked.seen(&[1, 2, 3, 4], |_| true, |_| false, at(400));
    assert_eq!(asked.by(&4), None);
}

/// Beside a message of the app's a window can be left out of one read.
#[test]
fn one_that_was_not_seen_for_a_moment_is_not_a_new_one() {
    let mut asked = Asked::new(COMES);
    asked.seen(&[1], |_| true, |_| false, at(0));
    asked.seen(&[], |_| true, |_| false, at(100));
    let press = Action::Press(on(A));
    asked.before(&press, at(200));
    asked.after(&press);
    asked.seen(&[1], |_| true, |_| false, at(300));
    assert_eq!(asked.by(&1), None);
    // Once it is gone its number can be another's.
    asked.seen(&[], |_| false, |_| false, at(400));
    asked.before(&press, at(500));
    asked.after(&press);
    asked.seen(&[1], |_| true, |_| false, at(600));
    assert_eq!(asked.by(&1), Some(Place::page(A, None)));
}

/// However long a platform's window takes: the page has 5 s less than what speaks against it is looked back for.
#[test]
fn the_page_has_what_a_browser_lets_it_have_less_than_any_other() {
    for (came, is) in [(14_999, true), (15_000, false)] {
        let mut asked = Asked::new(Duration::from_secs(20));
        asked.before(&Action::Press(on(A)), at(0));
        asked.after(&Action::Press(on(A)));
        asked.seen(&[1], |_| true, |_| false, at(came));
        assert_eq!(asked.by(&1).is_some(), is, "{came}");
    }
    // Another that asks at its last moment has its window 15 s after that at the earliest.
    for (pressed, is) in [(19_998, false), (19_999, true)] {
        let mut asked = Asked::new(Duration::from_secs(20));
        for (address, when) in [(B, 0), (A, pressed)] {
            asked.before(&Action::Press(on(address)), at(when));
            asked.after(&Action::Press(on(address)));
        }
        asked.seen(&[1], |_| true, |_| false, at(pressed + 1));
        assert_eq!(asked.by(&1).is_some(), is, "{pressed}");
    }
}

/// B was pressed for its window, which doesn't come. However late one comes then, it can be that.
#[test]
fn a_window_that_was_waited_for_in_vain_is_no_other_pages() {
    for (then, is) in [(A, None), (B, Some(Place::page(B, None)))] {
        let mut asked = Asked::new(COMES);
        let press = |asked: &mut Asked<i32>, address, when| {
            asked.before(&Action::Press(on(address)), at(when));
            asked.after(&Action::Press(on(address)));
        };
        press(&mut asked, B, 0);
        asked.awaits(&Place::page(B, None));
        asked.seen(&[], |_| true, |_| false, at(10_000));
        // It is waited for by both now.
        press(&mut asked, then, 31_000);
        asked.awaits(&Place::page(then, None));
        asked.seen(&[1], |_| true, |_| false, at(31_100));
        assert_eq!(asked.by(&1), is, "{then}");
        // One has come, and the next is told as ever.
        press(&mut asked, A, 60_000);
        asked.seen(&[1, 2], |_| true, |_| false, at(60_100));
        assert_eq!(asked.by(&2), Some(Place::page(A, None)));
    }
}
