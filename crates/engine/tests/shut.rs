//! A list of options that was opened is closed again, also if its options never came, and the receipt says so if it stays.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::Desk;
use engine::rules::{Caller, Level};
use hands::fake::{Entry, FakeApp, Twist, w};
use hands::{Action, Role};

const STAYS: &str = "Its list of options stays open.";

fn plans(options: &[&str]) -> Desk {
    let widgets =
        vec![w(Role::Window, "Form"), w(Role::Popup, "Plan").offers(options), w(Role::Text, "Ready")];
    let mut desk = Desk::new(vec![FakeApp::new(1, "Form", widgets)]);
    desk.caller = common::known(Caller::at(Level::Full));
    desk
}

#[test]
fn a_list_whose_options_come_too_late_is_closed_as_well() {
    // They would come once nobody waits any more.
    let desk = plans(&[]);
    let out = desk.does(&[("choose", "Plan", "Team")]);
    assert!(out.text.contains("It showed no options.") && !out.text.contains(STAYS), "{}", out.text);
    assert!(!desk.fake.world().apps[0].widgets[1].open);
    let folds = |e: &&Entry| matches!(e.action, Action::Fold(_));
    assert_eq!(desk.fake.world().journal.iter().filter(folds).count(), 1);
}

#[test]
fn a_list_that_cant_be_closed_is_told() {
    for (steps, step) in [
        (&[("click", "Plan", "")][..], 1),
        (&[("choose", "Plan", "Gold")], 1),
        (&[("click", "Plan", ""), ("wait", "Ready", "1")], 2),
    ] {
        let desk = plans(&["Free", "Team"]);
        // Whatever is done after the list was opened gets lost.
        desk.fake.world().twists.extend((2..99).map(|n| (n, Twist::Drop)));
        let text = desk.does(steps).text;
        let line = text.lines().find(|l| l.starts_with(&format!("{step}. "))).unwrap();
        assert!(line.contains(STAYS), "{steps:?}: {text}");
        assert_eq!(text.matches(STAYS).count(), 1, "{text}");
        assert!(desk.fake.world().now.0 < Duration::from_secs(5), "{text}");
    }
    // One that closes is nothing to speak of.
    let desk = plans(&["Free", "Team"]);
    let text = desk.does(&[("click", "Plan", ""), ("choose", "Plan", "Team")]).text;
    assert!(text.starts_with("2 steps, all confirmed.") && !text.contains(STAYS), "{text}");
}
