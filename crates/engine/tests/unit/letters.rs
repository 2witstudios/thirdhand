use super::*;

/// The short way through for plain letters comes to the same as the long one.
#[test]
fn plain_letters_come_to_the_same() {
    for label in ["", " ", "Save As...", "don't  Save", "A/B-c_9", "50% off!", "...", "x"] {
        let long = spaced(&format!("{label}\u{3000}"));
        assert_eq!(spaced(label), long, "{label:?}");
        assert_eq!(readable(label), readable(&format!("{label}\u{200b}")));
    }
}
