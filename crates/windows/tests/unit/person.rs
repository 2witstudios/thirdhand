use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_MORE_DATA, ERROR_SUCCESS};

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
fn the_session_of_these_tests_is_open() {
    assert_eq!(shut(), None);
    assert!(!is_locked() && can_work(true).is_ok() && !computer().is_empty());
}

#[test]
fn only_the_ordinary_desktop_is_one_to_work_on() {
    for (desktop, says) in [
        (Some("Default"), None),
        (Some("Screen-saver"), Some(Shut::Saver)),
        (Some("Winlogon"), Some(Shut::Screen)),
        (Some(""), Some(Shut::Screen)),
        (None, Some(Shut::Screen)),
    ] {
        assert_eq!(on(desktop, || true), says, "{desktop:?}");
    }
    // One that anybody can end shuts nothing.
    assert_eq!(on(Some("Screen-saver"), || false), Some(Shut::Open));
    assert_eq!(on(None, || false), Some(Shut::Screen));
}

/// Not knowing it in time counts as locked. One that hangs says nothing of the next, until too many do.
#[test]
fn a_look_without_an_answer_counts_as_locked() {
    static HANG: Looks = Looks(AtomicUsize::new(0));
    let hangs = || {
        loop {
            std::thread::park();
        }
    };
    let (soon, open, locked) = (Duration::from_millis(20), || None, Some(Shut::Locked));
    assert_eq!((HANG.shut(open, SOON), HANG.shut(|| Some(Shut::Saver), SOON)), (None, Some(Shut::Saver)));
    until_free(&HANG, 0);
    for _ in 1..Looks::MOST {
        assert_eq!(HANG.shut(hangs, soon), locked);
    }
    assert_eq!(HANG.shut(open, SOON), None);
    until_free(&HANG, Looks::MOST - 1);
    assert_eq!(HANG.shut(hangs, soon), locked);
    assert_eq!(HANG.shut(open, SOON), locked, "it has no thread left");
}

/// A look gives its place back just after it said.
fn until_free(looks: &Looks, left: usize) {
    while looks.0.load(Ordering::SeqCst) > left {
        std::thread::yield_now();
    }
}

#[test]
fn only_a_rule_that_is_off_or_not_there_leaves_it_to_the_person() {
    let text = |text: &str| text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    let on = |read, value: &[u8]| is_on(read, Some(value));
    assert!(!on(ERROR_FILE_NOT_FOUND, &[]) && !on(ERROR_SUCCESS, &text("0")) && !on(ERROR_SUCCESS, &[0; 4]));
    assert!(on(ERROR_SUCCESS, &text("1")) && on(ERROR_SUCCESS, &[1, 0, 0, 0]));
    // Whatever can't be read or understood may be one.
    assert!(on(ERROR_ACCESS_DENIED, &[]) && on(ERROR_SUCCESS, &text("yes")) && is_on(ERROR_MORE_DATA, None));
}

/// Another app has the first key, and then every one, with `MOD_NOREPEAT` as we take it or without. Each has a number of its own: a
/// second key under the same number lets go of the first.
#[test]
fn the_key_that_was_taken_is_the_one_that_is_said() {
    // The keys that it takes go with its thread.
    let said = || std::thread::spawn(|| lost(take())).join().unwrap();
    assert_eq!(said(), None, "a thirdhand that runs here has the key: quit it first");
    for form in [HOT_KEY_MODIFIERS(0), MOD_NOREPEAT] {
        let theirs = |id, (held, key): (HOT_KEY_MODIFIERS, VIRTUAL_KEY)| {
            // SAFETY: the key belongs to this thread.
            unsafe { RegisterHotKey(None, id, held | form, key.0.into()) }.unwrap();
        };
        theirs(0, KEYS[0]);
        let words = said().unwrap();
        assert!(words.ends_with(" Press Ctrl+Alt+Shift+Escape to stop agents."), "{form:?}: {words}");
        theirs(1, KEYS[1]);
        let words = said().unwrap();
        assert!(words.contains(" click thirdhand's icon beside the clock"), "{form:?}: {words}");
        // SAFETY: they are this thread's own.
        (0..2).for_each(|id| unsafe { UnregisterHotKey(None, id) }.unwrap());
    }
}
