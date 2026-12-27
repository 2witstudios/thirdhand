use super::*;

#[test]
fn what_asks_for_nothing() {
    for known in
        ["Up to date", "12:04", "Welcome back!", "The file could not be found.", "Settings", "文件已保存"]
    {
        assert!(statement(known), "{known}");
    }
    for unknown in [
        "Not found accounts get purged.",
        "When the update is complete, Bob gets it.",
        "OK sends this when the check is complete.",
        "Everyone gets new messages.",
        "Up to date?",
        "Up to date. Press OK to go on.",
        "Your balance is $5",
        "🗑",
    ] {
        assert!(!statement(unknown), "{unknown}");
    }
}

#[test]
fn what_can_be_refused() {
    let no = |text: &str, label: &str| refused(&[text], label, false).is_empty();
    assert!(no("Delete all 214 messages?", "Cancel") && no("Are you sure you want to delete it?", "No"));
    assert!(no("Möchten Sie die Datei wirklich löschen?", "Abbrechen"));
    assert!(!no("Keep these 40 photos?", "No") && !no("Do you want to cancel your order?", "Cancel"));
    assert!(!no("Save changes?", "No") && !no("Your order ships tomorrow.", "Cancel"));
    assert!(refused(&["New contact"], "Cancel", true).is_empty());
    assert!(!refused(&["Cancel subscription"], "Cancel", true).is_empty());
    assert!(!refused(&["Premium plan", "Renews 4 January"], "Cancel", false).is_empty());
    assert!(refused(&["Are you sure?", "This will delete everything."], "Cancel", false).is_empty());
}
