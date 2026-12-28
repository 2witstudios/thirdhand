use super::in_full;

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
