use super::*;

/// What isn't said to be unlocked and in use counts as locked.
#[test]
fn only_a_session_that_is_in_use_and_unlocked_is_not_locked() {
    let session = |state, flags| {
        is_used(&WTSINFOEX_LEVEL1_W { SessionState: state, SessionFlags: flags, ..Default::default() })
    };
    assert!(session(WTSActive, 1));
    for (state, flags) in [(WTSActive, 0), (WTSActive, -1), (WTSDisconnected, 1), (WTSConnected, 1)] {
        assert!(!session(state, flags), "{state:?} {flags}");
    }
}

/// These tests have windows on it, so somebody could work there.
#[test]
fn the_session_of_these_tests_is_not_locked() {
    assert!(!is_locked());
    assert!(!computer().is_empty());
}
