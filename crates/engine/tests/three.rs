//! A box that has a third state, as some systems have them.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::Ordering;

use common::Desk;
use hands::Role;
use hands::fake::{FakeApp, Twist, w};

/// A box can have three states, and nobody knows which comes next. A press on it did what it does if the mark is another
/// one.
#[test]
fn a_box_with_three_states_is_told_as_it_is() {
    let updates = |three| {
        let mut updates = w(Role::Checkbox, "Updates");
        updates.three = three;
        let widgets = vec![w(Role::Window, "Settings"), updates, w(Role::Button, "Save")];
        let desk = Desk::new(vec![FakeApp::new(1, "Settings", widgets)]);
        desk.person.yes.store(true, Ordering::SeqCst);
        desk
    };
    let desk = updates(true);
    for now in ["on", "mixed", "off", "on"] {
        let out = desk.does(&[("click", "Updates", "")]);
        assert!(out.text.contains(&format!("1. confirmed: click \"Updates\". It is {now}.")), "{}", out.text);
    }
    // One that is as it was before isn't.
    let desk = updates(false);
    desk.fake.world().twists.insert(1, Twist::Drop);
    let out = desk.does(&[("click", "Updates", "")]);
    assert!(out.failed && out.text.contains("It didn't change."), "{}", out.text);
}
