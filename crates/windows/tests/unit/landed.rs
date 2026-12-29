use super::*;

/// What a key can give, by the value of a field, the browser's own text of it and the text before the cursor.
fn after(value: &str, all: &str, before: &str, picked: &str, key: &str) -> Option<Vec<String>> {
    placed(value, all, before, picked).map(|f| f.after(&Chord::parse(key).unwrap()))
}

#[test]
fn a_line_break_at_the_end_is_never_cut_off() {
    let one = |a: &str| Some(vec![a.to_owned()]);
    let both = |a: &str, b: &str| Some(vec![a.to_owned(), b.to_owned()]);
    assert_eq!(after("An\n", "An\n", "An\n", "", "z"), one("An\nz"));
    // The browser leaves the last one out, so the cursor is before it or behind.
    assert_eq!(after("An\n", "An", "An", "", "z"), both("Anz\n", "An\nz"));
    assert_eq!(after("An\n", "An", "An", "", "backspace"), both("A\n", "An"));
    assert_eq!(after("An\n", "An", "A", "", "z"), one("Azn\n"));
}

#[test]
fn what_is_selected_is_replaced_and_another_text_says_nothing() {
    assert_eq!(after("Zoë Ann", "Zoë Ann", "Zo", "ë ", "z"), Some(vec!["ZozAnn".to_owned()]));
    assert_eq!(after("An\n", "Another", "An", "", "z"), None);
    assert_eq!(after("Ann", "Ann", "Bn", "", "z"), None);
}
