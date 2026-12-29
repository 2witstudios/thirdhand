use super::*;

#[test]
fn nothing_more_is_asked_while_the_app_has_the_front_for_us() {
    // This program has no windows and no time, so whatever is asked of it goes wrong.
    let window = El::app(i32::try_from(std::process::id()).unwrap());
    let ask = |lent| Met { lent, ..Met::default() }.ask(&window, clock::now());
    assert_eq!(ask(true), Ok(()));
    assert!(ask(false).is_err(), "it was asked");
}
