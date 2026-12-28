use super::*;

#[test]
fn the_pointer_is_still_from_when_it_was_first_seen_there() {
    let (mut was, at) = (None, |ms| Moment(Duration::from_millis(ms)));
    let mut look = |x, ms| seen_still(&mut was, CGPoint::new(x, 0.0), at(ms)).as_millis();
    assert_eq!([look(1.0, 100), look(1.0, 400), look(2.0, 500), look(2.0, 1200)], [0, 300, 0, 700]);
}

#[test]
fn a_click_of_ours_leaves_the_person_as_still_as_they_were() {
    let (ms, at) = (Duration::from_millis, |n| Moment(Duration::from_millis(n)));
    let ours = Ours { kind: CGEventType::LeftMouseDown, from: at(5000), to: at(5050), before: ms(2000) };
    let says = |said, now| theirs(Some(&ours), ms(said), at(now)).as_millis();
    // macOS means ours, right after it and later.
    assert_eq!([says(20, 5050), says(180, 5200)], [2050, 2200]);
    // They clicked after it, or before and ours never came.
    assert_eq!([says(100, 5200), says(2200, 5200)], [100, 2200]);
    assert_eq!(theirs(None, ms(180), at(5200)), ms(180));
}

#[test]
fn a_click_was_where_the_pointer_was_and_not_where_it_is() {
    let (mut last, at) = (None, |ms| Moment(Duration::from_millis(ms)));
    let mut asked = |click, x| seen_click(&mut last, at(click), || CGPoint::new(x, 0.0)).x as i32;
    // The same click a moment later, by an answer that differs a little. Then another one.
    assert_eq!([asked(1000, 1.0), asked(1002, 7.0), asked(998, 9.0), asked(1400, 9.0)], [1, 1, 1, 9]);
}
