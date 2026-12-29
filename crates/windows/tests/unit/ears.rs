use std::sync::atomic::AtomicU64;

use super::{in_full, note};

#[test]
fn windows_own_time_of_the_last_input_is_read_in_full() {
    // Where the 32 bits begin anew.
    const ANEW: u64 = 1 << 32;
    for (what, time, now, is) in [
        ("a while ago", Some(1_000), 5_000, 1_000),
        ("just now", Some(5_000), 5_000, 5_000),
        ("before they began anew, asked after it", Some(u32::MAX), ANEW + 20, ANEW - 1),
        ("after it", Some(5), ANEW + 20, ANEW + 5),
        ("not known", None, 5_000, 5_000),
        ("ahead of now", Some(5_016), 5_000, 5_000),
        ("ahead, where they begin anew", Some(10), ANEW - 6, ANEW - 6),
    ] {
        assert_eq!(in_full(time, now), is, "{what}");
    }
}

/// What `unheard` asks is whether the click was made at that time or later.
#[test]
fn a_move_stamped_later_than_a_click_still_to_come_doesnt_hide_it() {
    let click = 5_000;
    for (what, message, key, hidden) in [
        ("a move a step later", 5_016, false, false),
        ("a move in the same step", 5_000, false, false),
        ("a move before it", 4_984, false, false),
        ("a key in the same step", 5_000, true, true),
    ] {
        let mut heard = AtomicU64::new(0);
        note(&heard, message, click, key);
        assert_eq!(click < *heard.get_mut(), hidden, "{what}");
    }
}

#[test]
fn a_move_with_a_keys_time_doesnt_take_the_key_back() {
    let mut heard = AtomicU64::new(0);
    note(&heard, 5_000, 5_000, true);
    note(&heard, 5_000, 5_000, false);
    assert_eq!(*heard.get_mut(), 5_001);
}
