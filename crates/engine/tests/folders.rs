//! A row that is called like a folder only shows what is in it, unless its list asks where something goes.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::Desk;
use hands::Role;
use hands::fake::{FakeApp, Widget, w};

/// How often a click on the row asks, in a list of these.
fn asks(before: Vec<Widget>, row: &str) -> usize {
    let mut all = before;
    all.extend(["Zorp", row, "Quux"].map(|name| w(Role::Row, name)));
    let desk = Desk::new(vec![FakeApp::new(1, "App", all)]);
    desk.does(&[("click", row, "")]);
    desk.person.asked.lock().unwrap().len()
}

fn window(title: &str) -> Vec<Widget> {
    vec![w(Role::Window, title)]
}

#[test]
fn a_folder_is_looked_into() {
    for name in [
        "Inbox",
        "Trash",
        "Sent",
        "Recently Deleted",
        "Drafts (2)",
        "Junk 14",
        "Downloads",
        "Papierkorb",
        "已发送",
    ] {
        assert_eq!(asks(window("Mail"), name), 0, "{name}");
    }
    // Only as the whole name, and only a count beside it.
    for name in
        ["Trash all", "Empty Trash", "Sent $5", "Inbox: Delete", "Tra\u{455}h", "Trash, 3 items deleted"]
    {
        assert_eq!(asks(window("Mail"), name), 1, "{name}");
    }
}

#[test]
fn a_folder_where_something_goes_is_asked_about() {
    let near = |text: &str| [window("Mail"), vec![w(Role::Text, text)]].concat();
    for text in
        ["Move to", "Move to:", "Where should this go?", "Choose a folder", "Label as:", "In welchen Ordner?"]
    {
        assert_eq!(asks(near(text), "Trash"), 1, "{text}");
        // In a large window only what stands right before the list says what that is for.
        let lines = (0..60).map(|n| w(Role::Text, &format!("Line {n}")));
        let large = |last| window("Mail").into_iter().chain(lines.clone()).chain(last).collect::<Vec<_>>();
        assert_eq!(asks(large(Some(w(Role::Text, text))), "Trash"), 1, "{text}");
        assert_eq!(asks(large(None), "Trash"), 0);
    }
    let lines = (0..60).map(|n| w(Role::Text, &format!("Line {n}")));
    assert_eq!(asks(window("Move to a folder").into_iter().chain(lines).collect(), "Trash"), 1);
    assert_eq!(asks(near("Favorites"), "Trash"), 0);
    // A text that could not be read can be "Move to".
    assert_eq!(asks(near(" "), "Trash"), 1);
    assert_eq!(asks(vec![w(Role::Dialog, "Mail")], "Trash"), 1);
}
