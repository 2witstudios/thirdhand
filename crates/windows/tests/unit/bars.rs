use super::*;

/// Both windows of an app have a menu "Edit". The agent's was judged, and then the person's came to be the first.
#[test]
fn an_item_goes_to_the_window_that_was_judged() {
    let (theirs, agents) = (7, 8);
    let menus = || vec![("File", theirs), ("Edit", theirs), ("File", agents), ("Edit", agents)];
    let taken = |judged| first(menus(), |m| m.0 == "Edit", judged, |m| m.1);
    assert_eq!(taken(Some(agents)), Some(("Edit", agents)));
    assert_eq!(taken(None), Some(("Edit", theirs)));
    // It lost its menu, or is gone: then none.
    assert_eq!(taken(Some(9)), None);
}
