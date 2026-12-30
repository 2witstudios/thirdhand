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

#[test]
fn a_key_that_may_not_have_gone_stays_silent() {
    for looks in [true, false] {
        assert_eq!(answer(Answer::Silent, looks), Answer::Silent);
    }
    assert_eq!(answer(Answer::Shown, true), Answer::Promised);
    assert_eq!(answer(Answer::Shown, false), Answer::Told);
}

#[test]
fn a_password_field_that_is_gone_got_nothing() {
    assert!(changed(Some(0), Some(1)) && changed(Some(3), Some(2)));
    assert!(!changed(Some(3), None) && !changed(Some(3), Some(3)) && !changed(None, Some(3)));
}

/// Whether the last of these keys is seen to land, of browser 1 in the page 7.
fn seen(before: &[(u32, Meant, &str)], key: &str) -> bool {
    let (mut keys, key, page) = (Keys(Vec::new()), Chord::parse(key).unwrap(), Meant::Page((vec![7], 0)));
    for (pid, meant, first) in before {
        keys.of(*pid, meant).goes(&Chord::parse(first).unwrap());
    }
    keys.of(1, &page).goes(&key);
    keys.landed(1, &page, &key, 0)
}

#[test]
fn a_key_judged_for_something_else_in_that_browser_never_passes_for_a_later_one() {
    let page = |n| Meant::Page((vec![n], 0));
    assert!(seen(&[], "n"));
    assert!(!seen(&[(1, page(7), "n")], "n"));
    // It can wait in the browser until the cursor is in the page.
    assert!(!seen(&[(1, Meant::Own, "n")], "n") && !seen(&[(1, Meant::Own, "n")], "shift+n"));
    // Nobody knows which page that was.
    assert!(!seen(&[(1, Meant::Untold, "a")], "n"));
    assert!(seen(
        &[(1, Meant::Own, "a"), (1, page(8), "n"), (2, Meant::Own, "n"), (2, Meant::Untold, "n")],
        "n"
    ));
}

#[test]
fn looking_leaves_nothing_behind_that_stops_the_next() {
    let (mut keys, n, page) = (Keys(Vec::new()), Chord::parse("n").unwrap(), Meant::Page((vec![7], 0)));
    for _ in 0..3 {
        keys.of(1, &page).goes(&n);
        assert!(keys.landed(1, &page, &n, 0));
    }
    // A Backspace on its way in the address field stops a letter over two characters, and leaves nothing of that letter there.
    let back = Chord::parse("backspace").unwrap();
    keys.of(1, &Meant::Own).goes(&back);
    keys.of(1, &page).goes(&n);
    assert!(!keys.landed(1, &page, &n, 2));
    let other = Meant::Page((vec![8], 0));
    keys.of(1, &other).goes(&n);
    assert!(keys.landed(1, &other, &n, 0), "nothing like it is on its way into that page");
}

#[test]
fn a_page_that_takes_long_is_left_without_a_sign() {
    let (from, hour) = (clock::now(), std::time::Duration::from_secs(3600));
    assert_eq!(soon(from + hour, || Some(1)), Some(1));
    // It never answers while the other end is kept.
    let (_kept, never) = std::sync::mpsc::channel::<i32>();
    assert_eq!(soon(from + std::time::Duration::from_secs(5), move || never.recv().ok()), None);
    assert!(clock::now().since(from) < std::time::Duration::from_secs(3), "the front was lent all the while");
}
