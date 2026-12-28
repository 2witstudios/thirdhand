//! What a session says of the cursor.

use super::*;

#[test]
fn a_window_named_for_what_has_the_cursor_tells_nothing() {
    let all: Vec<Control> = [Role::Window, Role::Dialog, Role::Field, Role::Button]
        .into_iter()
        .zip(1..)
        .map(|(role, id)| Control { id: Id(id), role, ..Control::default() })
        .collect();
    let windows: Vec<bool> = (1..=5).map(|id| is_window(Id(id), &all)).collect();
    // The last is one that the look doesn't show. That is known, so its number stays.
    assert_eq!(windows, [true, true, false, false, false]);
}
