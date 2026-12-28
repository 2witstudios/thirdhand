use std::time::Duration;

use super::*;

#[test]
fn a_key_goes_by_its_own_time() {
    let at = |ms| Moment(Duration::from_millis(ms));
    let went = |new, last| went(at(100), at(200), new, at(last));
    assert_eq!([went(0, 150), went(1, 150)], [None, Some(at(150))]);
    // Counted late, though it came before or after.
    assert_eq!([went(1, 99), went(1, 201)], [None; 2]);
    // Two at once, of which the second was after it.
    assert_eq!(went(2, 300), Some(at(100)));
}
