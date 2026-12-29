use super::*;

/// What isn't said to be unlocked and in use counts as locked.
#[test]
fn only_a_session_that_is_in_use_and_unlocked_is_not_locked() {
    let at = |level, state, flags| {
        let said = WTSINFOEX_LEVEL1_W { SessionState: state, SessionFlags: flags, ..Default::default() };
        is_used(Some(WTSINFOEXW { Level: level, Data: WTSINFOEX_LEVEL_W { WTSInfoExLevel1: said } }))
    };
    let session = |state, flags| at(1, state, flags);
    assert!(session(WTSActive, 1));
    assert!(!is_used(None), "the call failed, or gave less than all of it");
    assert!(!at(2, WTSActive, 1), "it speaks of something else");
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

/// Not knowing it in time counts as locked. One that hangs says nothing of the next, until too many do.
#[test]
fn a_look_without_an_answer_counts_as_locked() {
    static LOOKS: Looks = Looks(AtomicUsize::new(0));
    static HANG: Looks = Looks(AtomicUsize::new(0));
    let hangs = || {
        loop {
            std::thread::park();
        }
    };
    let soon = Duration::from_millis(20);
    assert!(!LOOKS.locked(|| false, SOON) && LOOKS.locked(|| true, SOON));
    for _ in 1..Looks::MOST {
        assert!(HANG.locked(hangs, soon));
    }
    assert!(!HANG.locked(|| false, SOON));
    until_free(&HANG, Looks::MOST - 1);
    assert!(HANG.locked(hangs, soon));
    assert!(HANG.locked(|| false, SOON), "it has no thread left");
}

/// A look gives its place back just after it said.
fn until_free(looks: &Looks, left: usize) {
    while looks.0.load(Ordering::SeqCst) > left {
        std::thread::yield_now();
    }
}
