use super::*;

#[test]
fn known_names() {
    for name in ["Undo", "Print…", "Show grid", "查看订单", "Nach oben anzeigen", "Find…", "OPEN…"]
    {
        assert!(harmless(name), "{name}");
    }
    for name in [
        "",
        "Open",
        "Print",
        "Show password",
        "Show ➜ Delete all",
        "Preview\nPublish now",
        "View * Pay now",
        "Copy = Send",
        "Preview and publish",
        "Browse",
        "Read for $5",
        "Undo, then send",
        "Merge",
        "Show profile publicly",
        "Unmute",
        "Mute",
        "Reload",
        "Sign Out",
        "View/Sign",
        "Aktualisieren",
    ] {
        assert!(!harmless(name), "{name}");
    }
}

/// What is known to be harmless has no risky word in it, unless it is listed as a phrase.
#[test]
fn no_harmless_name_is_a_risky_word() {
    for name in NAMES.all().chain(SAVES.all()) {
        let words = spaced(name);
        assert!(HARMLESS.is(&words) || said(&RISKY, &words).is_empty(), "{name}");
    }
}
