//! A box that has a third state, as some systems have them.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::Ordering;

use common::Desk;
use hands::Role;
use hands::fake::{FakeApp, Twist, w};

/// A box can have three states, and the third is also what one has that couldn't be read. So a press that leads to it or
/// away from it hasn't failed, and isn't proved.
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
    for (now, said) in [("on", "confirmed"), ("mixed", "SENT"), ("off", "SENT"), ("on", "confirmed")] {
        let out = desk.does(&[("click", "Updates", "")]);
        assert!(out.text.contains(&format!("1. {said}")) && !out.failed, "{}", out.text);
        assert!(
            out.text.contains(&format!("\"Updates\" {now}")) && !out.text.contains("nothing"),
            "{}",
            out.text
        );
    }
    // One that is as it was before isn't, off or on.
    for turn in [1, 2] {
        let desk = updates(false);
        desk.fake.world().twists.insert(turn, Twist::Drop);
        let clicks = || desk.does(&[("click", "Updates", "")]);
        if turn == 2 {
            let out = clicks();
            assert!(out.text.contains("1. confirmed") && out.text.contains("\"Updates\" on"), "{}", out.text);
        }
        let out = clicks();
        assert!(out.failed && out.text.contains("It didn't change."), "{turn}: {}", out.text);
    }
}
