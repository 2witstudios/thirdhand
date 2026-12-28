use super::*;

#[test]
fn whoever_waits_for_their_turn_can_be_stopped() {
    let first = Turn::take(&|| false);
    assert!(first.is_some());
    let looks = std::cell::Cell::new(0);
    let over = || {
        looks.set(looks.get() + 1);
        looks.get() > 3
    };
    assert!(Turn::take(&over).is_none());
    drop(first);
    assert!(Turn::take(&|| false).is_some());
}
