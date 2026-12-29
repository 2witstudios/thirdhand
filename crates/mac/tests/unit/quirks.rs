use super::*;

#[test]
fn what_is_missing_is_done_without() {
    assert!(symbol(c"/no/such/library", c"dlsym").is_none());
    assert!(symbol(c"/usr/lib/libSystem.B.dylib", c"no_such_call").is_none());
    assert!(symbol(c"/usr/lib/libSystem.B.dylib", c"dlsym").is_some());
    // No process has this number, so nothing is brought forward.
    assert!(!bring_without_windows(u64::MAX));
}

#[test]
fn it_is_locked_if_the_session_says_so() {
    let says = |name, is: &CFType| {
        locked_by(&CFDictionary::from_slices(&[&*CFString::from_static_str(name)], &[is]))
    };
    let key = "CGSSessionScreenIsLocked";
    assert!(says(key, CFBoolean::new(true).as_ref()) && says(key, CFNumber::new_i32(1).as_ref()));
    assert!(!says(key, CFBoolean::new(false).as_ref()) && !says(key, CFNumber::new_i32(0).as_ref()));
    // Unlocked, it isn't there.
    assert!(!says("kCGSSessionOnConsoleKey", CFBoolean::new(true).as_ref()));
}

#[test]
fn a_pop_up_is_a_pages_button_only_if_both_signs_say_so() {
    assert!(!browsers_own(Some(true), false));
    // A page can have its list say so too.
    assert!(browsers_own(Some(true), true));
    for says in [Some(false), None] {
        assert!(browsers_own(says, false) && browsers_own(says, true), "{says:?}");
    }
}
