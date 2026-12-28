use std::collections::HashMap;

use super::pressed;

/// They clicked while the front was changing, so Windows named no window. A page's question that came after that got none of it.
#[test]
fn what_nobody_had_counts_only_for_a_window_that_was_there() {
    let (nobody, dialog) = (0, 7);
    let theirs = HashMap::from([(nobody, 100)]);
    assert!(pressed(&theirs, dialog, None, 50), "it isn't known that it came later");
    assert!(pressed(&theirs, dialog, Some(90), 50), "it can have been there by then");
    assert!(!pressed(&theirs, dialog, Some(101), 50));
    assert!(pressed(&HashMap::from([(nobody, 100), (dialog, 120)]), dialog, Some(101), 50), "in it itself");
}
