use super::*;

#[test]
fn only_the_chosen_apps_may_be_used() {
    let chosen = |of: Option<&str>| of == Some("com.apple.Notes");
    assert!(may("com.apple.Notes", chosen));
    assert!(!may("com.apple.mail", chosen));
    for nameless in ["", "*"] {
        assert!(!may(nameless, |of| of.is_some()), "no app is meant by {nameless:?}");
        assert!(may(nameless, |of| of.is_none()));
    }
    // Leave for all counts for each, whatever macOS says of the one.
    assert!(may("com.apple.mail", |of| of.is_none()));
}

#[test]
fn a_string_of_macos_is_looked_up_by_its_name() {
    // An old one that every Mac has, since the new ones aren't there yet.
    let old = constant(c"kAXTrustedCheckOptionPrompt").map(ToString::to_string);
    assert_eq!(old.as_deref(), Some("AXTrustedCheckOptionPrompt"));
    assert!(constant(c"kAXNoSuchThing").is_none());
}

#[test]
fn a_yes_to_some_apps_is_no_yes_to_all() {
    let none = None::<fn() -> bool>;
    assert_eq!(sums_up(false, none), Allowed::Nothing);
    assert_eq!(sums_up(true, none), Allowed::All, "before 27.3 there is only one switch");
    assert_eq!(sums_up(true, Some(|| false)), Allowed::Chosen);
    assert_eq!(sums_up(true, Some(|| true)), Allowed::All);
    assert_eq!(sums_up(false, Some(|| false)), Allowed::Nothing);
}
