use std::collections::HashMap;

use engine::view::Id;

use super::{another_tab, pressed};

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

/// The agent's click made the page ask something, and as long as that is open the browser tells none of its tabs.
#[test]
fn no_tab_told_is_no_tab_closed() {
    let (first, second) = (Some(Id(1)), Some(Id(2)));
    assert!(!another_tab((2, first), (0, None)));
    assert!(!another_tab((2, first), (2, first)));
    assert!(!another_tab((2, first), (3, second)), "one more that came isn't one closed");
    assert!(another_tab((2, first), (1, second)));
    assert!(another_tab((2, first), (2, second)), "one still listed that is closed");
    assert!(!another_tab((0, None), (0, None)), "an app without tabs");
}
