use super::*;

#[test]
fn keys_stand_for_an_item_only_with_all_that_is_held() {
    let is = |keys: &str, letter: &str, key, held| {
        stands_for(&Chord::parse(keys).unwrap_or_default(), letter, key, held)
    };
    assert!(is("cmd+s", "s", Some(1), 0));
    assert!(!is("cmd+shift+s", "s", Some(1), 0) && is("cmd+shift+s", "s", Some(1), SHIFT));
    assert!(!is("s", "s", Some(1), 0) && is("ctrl+s", "s", None, CONTROL | NO_COMMAND));
    // Keys without a letter are known by their number.
    assert!(is("cmd+left", "", Some(123), 0) && !is("cmd+left", "", Some(124), 0));
    assert!(!is("cmd+left", "", None, 0));
}
