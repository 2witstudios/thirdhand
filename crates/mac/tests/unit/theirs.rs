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

/// One that is listened to for long, whose last key or click was in `first`.
fn used(key: usize, first: &El, ago: u64) {
    let before = |ms| Moment(clock::now().0.saturating_sub(Duration::from_millis(ms)));
    with(key, |seen| {
        (seen.began, seen.window) = (before(3_600_000), Some(first.clone()));
        // Nothing that is pressed on this computer meanwhile counts.
        seen.front = false;
        seen.used.push((first.clone(), before(ago)));
    });
}

const LATELY: Duration = Duration::from_secs(20);

#[test]
fn only_the_window_they_were_in_counts() {
    let (key, first, second) = (usize::MAX - 2, El::app(1), El::app(2));
    let may = |window| may_have_used(key, window, LATELY);
    used(key, &first, 5_000);
    assert_eq!((may(&first), may(&second)), (Some(true), Some(false)));
    used(key, &first, 21_000);
    assert_eq!((may(&first), may(&second)), (Some(false), Some(false)));
    // Where it isn't known in which, it counts for each.
    lock(&SEEN).get_mut(&key).unwrap().unknown = Some(clock::now());
    assert_eq!((may(&first), may(&second)), (Some(true), Some(true)));
    // Nobody listened for so long.
    lock(&SEEN).get_mut(&key).unwrap().began = clock::now();
    assert_eq!((may(&first), may(&second)), (None, None));
    forget(key);
    assert_eq!(may(&first), None);
}

/// A click goes to another window, and the app says so two seconds later. Then a window for files comes on that one.
#[test]
fn what_got_the_keyboard_after_a_click_can_have_had_the_click() {
    let (key, first, second, third) = (usize::MAX - 3, El::app(1), El::app(2), El::app(3));
    let may = |window| may_have_used(key, window, LATELY);
    used(key, &first, 2_000);
    has_keys(key, second.clone());
    assert_eq!((may(&first), may(&second), may(&third)), (Some(true), Some(true), Some(false)));
    // As long as the click counts, and not from when it got the keyboard.
    used(key, &first, 21_000);
    has_keys(key, second.clone());
    assert_eq!(may(&second), Some(false));
    forget(key);
}

/// The app never said which window they clicked in, and then the one for files has the keyboard. Behind another app it gets that too when
/// it is ours, and what they did there a moment before was in another window.
#[test]
fn a_window_that_got_the_keyboard_in_front_can_be_what_they_brought() {
    let (key, first, panel) = (usize::MAX - 4, El::app(1), El::app(2));
    for front in [true, false] {
        used(key, &first, 2_000);
        lock(&SEEN).get_mut(&key).unwrap().front = front;
        has_keys(key, panel.clone());
        assert_eq!(may_have_brought(key, &panel, LATELY), front);
        assert!(!may_have_brought(key, &first, LATELY));
    }
    forget(key);
}
