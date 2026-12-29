use std::time::Duration;

use super::*;

#[test]
fn a_list_that_is_shutting_gets_no_key() {
    let at = |ms| Moment(Duration::from_millis(ms));
    let shut = |told: Option<u64>, had, escaped| Shut { told: told.map(|t| (at(t), at(t))), had, escaped };
    // It had a menu and has none any more: the person has shut it, or we have. Its window can still be there.
    for told in [None, Some(1000)] {
        assert!(!shut(told, true, false).wants_key(Ok(false), at(1000), at(9000)));
    }
    // It has one, and that has had its time or not.
    let one = shut(Some(1100), true, false);
    assert!(!one.wants_key(Ok(true), at(1000), at(1499)) && one.wants_key(Ok(true), at(1000), at(1500)));
    // A browser's never had one inside a button.
    let browsers = shut(None, false, false);
    assert!(
        !browsers.wants_key(Ok(false), at(1000), at(1399))
            && browsers.wants_key(Ok(false), at(1000), at(1400))
    );
    // The app says nothing, or had the key already.
    assert!(!one.wants_key(Err(Lost::Late), at(1000), at(9000)));
    assert!(!shut(Some(1100), true, true).wants_key(Ok(true), at(1000), at(9000)));
}
