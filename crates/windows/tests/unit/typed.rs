use super::*;

/// App 7 has it from 100 to 200, and a key comes then.
fn told(at: u64) -> Option<(u32, u64)> {
    let mut typed = Typed::new();
    assert_eq!(typed.begins(7, 100), None);
    typed.over(200);
    typed.pressed(at)
}

#[test]
fn a_key_is_told_if_it_can_have_come_in_that_time() {
    assert_eq!(told(99), None);
    assert_eq!(told(100), Some((7, 100)));
    assert_eq!(told(140), Some((7, 140)));
    assert_eq!(told(200), Some((7, 200)));
    assert_eq!(told(201), None);
}

#[test]
fn a_key_that_was_heard_before_the_app_was_seen_counts() {
    let mut typed = Typed::new();
    assert_eq!(typed.pressed(120), None);
    assert_eq!(typed.begins(7, 110), Some((7, 120)));
}

#[test]
fn each_time_is_told_once() {
    let mut typed = Typed::new();
    typed.begins(7, 100);
    assert!(typed.pressed(120).is_some());
    assert_eq!(typed.pressed(140), None);
    // It is still the same time.
    assert_eq!(typed.begins(7, 160), None);
    typed.over(200);
    typed.begins(7, 300);
    assert_eq!(typed.pressed(310), Some((7, 310)));
}

#[test]
fn another_app_ends_the_time_of_the_first() {
    let mut typed = Typed::new();
    typed.begins(7, 100);
    typed.begins(8, 200);
    assert_eq!(typed.pressed(250), Some((8, 250)));
    assert_eq!(typed.pressed(250), None);
    assert_eq!(typed.pressed(150), Some((7, 150)));
}

#[test]
fn a_report_that_comes_later_has_the_earlier_time() {
    let mut typed = Typed::new();
    assert_eq!(typed.pressed(100), None);
    // It was seen before it was reported, and is gone again by then.
    assert_eq!(typed.begins(7, 110), None);
    typed.over(120);
    assert_eq!(typed.since(8, 90), None);
    assert_eq!(typed.since(7, 100), Some((7, 100)));
}
