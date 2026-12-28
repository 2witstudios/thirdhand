use super::*;

/// None of them runs, and nothing is listened to: that is how it is for a browser before it is first looked at.
const BROWSER: u32 = u32::MAX - 1;
const OTHER: u32 = u32::MAX - 2;

/// One test, as all of it is one record.
#[test]
fn a_touch_counts_for_the_app_that_got_it_and_for_all_if_nobody_knows() {
    let start = tick();
    ears().before.store(0, SeqCst);
    touched(true, Some(OTHER));
    assert!(may_have_used(OTHER, start) && !may_have_used(BROWSER, start), "they were in the other app");
    touched(false, Some(BROWSER));
    assert!(may_have_used(BROWSER, start), "they were in the browser");
    assert!(!may_have_used(BROWSER, tick() + 1), "and that is over");

    let (later, unknown) = (tick() + 1, u32::MAX - 3);
    ears().before.store(later, SeqCst);
    assert!(may_have_used(unknown, later), "before we listened it can have been any app");
    assert!(!may_have_used(unknown, later + 1));

    ears().before.store(0, SeqCst);
    assert!(!may_have_used(unknown, start));
    touched(false, None);
    assert!(may_have_used(unknown, start), "while the front changes it can be for any app");
}
