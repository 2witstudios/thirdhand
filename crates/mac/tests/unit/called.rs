use super::*;

fn ms(n: u64) -> Moment {
    Moment(Duration::from_millis(n))
}

#[test]
fn a_click_is_judged_by_the_last_look_before_it() {
    let looks = [("early", ms(0)), ("notice", ms(8_000)), ("window", ms(8_300)), ("clicked", ms(8_400))];
    let then = |click| last_before(looks.iter(), ms(8_450), Duration::from_millis(click)).copied();
    assert_eq!([then(20), then(100), then(300)], [Some("clicked"), Some("window"), Some("notice")]);
    assert_eq!(then(60_000), Some("early"));
    assert_eq!(last_before([].iter(), ms(1), Duration::ZERO), None::<&u8>);
}

#[test]
fn a_window_that_came_just_before_the_click_isnt_what_they_meant() {
    // Looked at every 50 ms, and there from 1.0 s on.
    let looks: Vec<_> = (0..60).map(|n| (n >= 20, ms(n * 50))).collect();
    let click_at =
        |at: u64| meant(looks.iter(), ms(2_000), Duration::from_millis(2_000 - at), |there| *there);
    assert_eq!([click_at(950), click_at(1_050), click_at(1_399)], [false; 3]);
    assert_eq!([click_at(1_400), click_at(1_450)], [true; 2]);
    // It was there once, and something else lay over it as they clicked.
    let looks = [(true, ms(0)), (false, ms(500))];
    assert!(!meant(looks.iter(), ms(600), Duration::from_millis(50), |there| *there));
}

#[test]
fn looks_are_kept_as_long_as_a_click_counts_and_one_more() {
    let mut looks: Vec<_> = (0..40).map(|n| ((), ms(n * 100))).collect();
    forget_old(&mut looks, ms(3_900));
    assert_eq!((looks[0].1, looks.len()), (ms(2_500), 15));
    forget_old(&mut looks, ms(60_000));
    assert_eq!(looks.len(), 1);
}
