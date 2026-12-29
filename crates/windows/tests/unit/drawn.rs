use super::*;

/// What can't be told counts as not drawn, and what isn't Chromium's isn't judged.
#[test]
fn a_page_without_a_window_is_not_drawn() {
    let desktop = desk::shell();
    assert_eq!(of(desktop, desktop, desktop), None, "the desktop shows no page of a browser");
    let now = clock::now();
    assert!(!told(0, now) && !told(-1, now));
    came(desktop, Moment::default());
    assert!(lock(&SHOWN).as_ref().is_none_or(|all| !all.contains_key(&desktop)), "only pages are kept");
}

/// One that was just shown isn't told yet as it is now.
#[test]
fn a_page_counts_from_a_while_after_its_window_is_shown() {
    // Any window that is shown will do.
    let window = desk::shell();
    let shown = clock::now();
    lock(&SHOWN).get_or_insert_default().insert(window, shown);
    assert!(!told(window, shown) && !told(window, shown + quirks::DRAWS / 2));
    assert!(told(window, shown + quirks::DRAWS));
    lock(&SHOWN).get_or_insert_default().clear();
}
