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

/// What a session asks before it puts something into a window, for an app of these tests' own numbers.
fn with(key: usize, seen: impl FnOnce(&mut Seen)) {
    watch(key, 1);
    seen(lock(&SEEN).get_mut(&key).unwrap());
}

#[test]
fn what_they_did_is_kept_for_each_window_and_what_isnt_known_for_all() {
    let key = usize::MAX;
    let window = El::app(1);
    with(key, |seen| {
        seen.used.push((window.clone(), at(3)));
        seen.unknown = Some(at(5));
    });
    assert_eq!(uses(key, None), vec![(Some(window), at(3)), (None, at(5))]);
    forget(key);
    assert_eq!(uses(key, None), Vec::new());
}

/// The app is behind, so what they press goes elsewhere.
#[test]
fn nothing_counts_while_the_app_is_behind() {
    let key = usize::MAX - 1;
    with(key, |seen| (seen.front, seen.from) = (false, at(0)));
    assert_eq!(uses(key, Some(&El::app(1))), Vec::new());
    forget(key);
}
