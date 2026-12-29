use std::time::Duration;

use super::*;

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

/// App 7 has it from 100 to 200, and a key comes between these two.
fn told(first: u64, last: u64) -> Option<(u32, Moment)> {
    let mut typed = Typed::new();
    assert_eq!(typed.begins(7, at(100)), None);
    typed.over(at(200));
    typed.pressed(at(first), at(last))
}

#[test]
fn a_key_is_told_if_it_can_have_come_in_that_time() {
    assert_eq!(told(80, 99), None);
    assert_eq!(told(90, 110), Some((7, at(100))));
    assert_eq!(told(140, 160), Some((7, at(140))));
    assert_eq!(told(190, 215), Some((7, at(190))));
    assert_eq!(told(201, 220), None);
}

#[test]
fn a_key_that_was_heard_before_the_app_was_seen_counts() {
    let mut typed = Typed::new();
    assert_eq!(typed.pressed(at(95), at(120)), None);
    assert_eq!(typed.begins(7, at(110)), Some((7, at(110))));
}

#[test]
fn each_time_is_told_once() {
    let mut typed = Typed::new();
    typed.begins(7, at(100));
    assert!(typed.open(7) && !typed.open(8));
    assert!(typed.pressed(at(120), at(130)).is_some());
    assert_eq!(typed.pressed(at(140), at(150)), None);
    // It is still the same time.
    assert_eq!(typed.begins(7, at(160)), None);
    typed.over(at(200));
    assert!(!typed.open(7));
    typed.begins(7, at(300));
    assert_eq!(typed.pressed(at(310), at(320)), Some((7, at(310))));
}

#[test]
fn another_app_ends_the_time_of_the_first() {
    let mut typed = Typed::new();
    typed.begins(7, at(100));
    typed.begins(8, at(200));
    assert_eq!(typed.pressed(at(250), at(260)), Some((8, at(250))));
    assert_eq!(typed.pressed(at(250), at(260)), None);
    assert_eq!(typed.pressed(at(150), at(160)), Some((7, at(150))));
}
