use super::*;

fn at(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

#[test]
fn a_key_or_a_click_is_meant_for_the_window_that_had_the_keyboard_then() {
    // Since when it has the keyboard, now, their last key and click, whether another window gets it now.
    for (from, now, key, click, goes, meant_at) in [
        (1_000, 5_000, 900, 800, false, None),
        (1_000, 5_000, 3_000, 800, false, Some(3_000)),
        (1_000, 5_000, 900, 4_000, false, Some(4_000)),
        // It was the click that brought the other one.
        (1_000, 5_000, 900, 4_900, true, None),
        (1_000, 5_000, 3_000, 4_900, true, Some(3_000)),
        (1_000, 5_000, 900, 4_000, true, Some(4_000)),
        (1_000, 5_000, 900, 4_900, false, Some(4_900)),
    ] {
        assert_eq!(
            meant(at(from), at(now), at(key), at(click), goes),
            meant_at.map(at),
            "{from} {key} {click} {goes}"
        );
    }
}
