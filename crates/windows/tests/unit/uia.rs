use super::*;

/// The desktop's own window is neither a box nor a radio button, so it says nothing about being on.
#[test]
fn what_says_nothing_about_being_on_is_not_told_as_off() {
    let desktop = window(crate::desk::shell(), true).unwrap();
    assert_eq!((desktop.tick(false), desktop.tick(true)), (None, None));
    // Asked the other way it seems to say something.
    assert!(!desktop.yes(UIA_SelectionItemIsSelectedPropertyId));
    // And so both a box and a radio button are told as neither on nor off.
    assert_eq!([false, true].map(|radio| crate::read::tick(&desktop, radio)), [Tick::Mixed; 2]);
}
