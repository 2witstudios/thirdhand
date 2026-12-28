use super::*;

#[test]
fn the_words_are_those_of_the_macos_it_runs_on() {
    for (version, page) in [
        ((15, 8), "Accessibility,"),
        ((26, 7), "Accessibility,"),
        ((27, 0), "Device Control and Data Access,"),
        ((27, 2), "Device Control and Data Access,"),
        ((27, 3), "System & App Protection Override,"),
        ((28, 0), "System & App Protection Override,"),
    ] {
        assert!(to_do_on(version.0, version.1).starts_with(page), "{version:?}");
    }
    assert!(!to_do().is_empty());
}
