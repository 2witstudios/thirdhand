use std::collections::HashMap;

use engine::claims::ELSEWHERE;
use engine::view::Id;

use super::{another_tab, has_tabs, of_the_agent, outermost, pressed};
use crate::bar::ASKS;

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

/// A tab can close at any time, also long after the step that made it close.
#[test]
fn in_a_browser_the_tab_that_is_up_is_told_and_the_agents() {
    let (first, second) = (Some(Id(1)), Some(Id(2)));
    assert_eq!(of_the_agent(Some(&first), (2, first)), Ok(()));
    assert_eq!(of_the_agent(Some(&first), (1, second)), Err(ELSEWHERE));
    assert_eq!(of_the_agent(Some(&first), (0, None)), Err(ASKS));
    assert_eq!(of_the_agent(None, (0, None)), Err(ASKS));
    assert_eq!(of_the_agent(None, (1, first)), Ok(()), "it used nothing there, and the claim says what then");
    assert_eq!(of_the_agent(Some(&None), (1, first)), Err(ELSEWHERE), "it only answered a question there");
    assert_eq!(of_the_agent(Some(&None), (1, None)), Err(ELSEWHERE), "nobody says which is up");
}

/// OK in a page's question, in a browser that nobody has listed: the tab was told before, and that is enough to ask for it.
#[test]
fn a_browser_is_known_by_its_tabs_too() {
    let tab = Some(Id(1));
    assert!(has_tabs(true, false, None, (0, None)), "one that is listed");
    assert!(has_tabs(false, true, Some(&tab), (0, None)), "its page asks something");
    assert!(has_tabs(false, true, None, (2, tab)));
    assert!(
        !has_tabs(false, true, None, (0, None)) && !has_tabs(false, true, Some(&None), (0, None)),
        "Electron"
    );
    assert!(!has_tabs(false, false, Some(&tab), (2, tab)), "any other app with tabs");
}

/// A bubble in a find bar in a browser's window: the tabs are the browser's.
#[test]
fn what_belongs_to_a_window_goes_by_that_one() {
    let owner = |window| (window > 1).then(|| window - 1);
    assert_eq!((outermost(3, owner), outermost(1, owner)), (1, 1));
    assert_eq!(outermost(7, Some), 7, "one that names itself comes to an end");
}
