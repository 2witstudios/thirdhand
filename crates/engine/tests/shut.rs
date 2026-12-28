//! A list of options that was opened is closed again, also if its options never came, and the receipt says so if it stays.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::Desk;
use engine::rules::{Caller, Level};
use hands::fake::{Does, Entry, FakeApp, Twist, w};
use hands::{Action, Moment, Role, What};

const STAYS: &str = "Its list of options stays open.";

fn plans(options: &[&str]) -> Desk {
    let plan = w(Role::Popup, "Plan").offers(options);
    let widgets = vec![w(Role::Window, "Form"), plan, w(Role::Text, "Ready"), w(Role::Button, "Go")];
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

/// The first press only seemed lost: it is done long after the second, and after the choice.
#[test]
fn a_list_that_comes_up_once_more_is_closed_before_the_answer() {
    let mut again = 0;
    for ms in (1_000..1_600).step_by(5) {
        let desk = plans(&["Free", "Team"]);
        desk.fake.world().twists.insert(1, Twist::Delay(ms));
        let out = desk.does(&[("choose", "Plan", "Team")]);
        assert_eq!(common::confirmed(&out), 1, "{ms}: {}", out.text);
        let world = desk.fake.world();
        assert!(!world.apps[0].widgets[1].open && !out.text.contains(STAYS), "{ms}: {}", out.text);
        // Chosen, and closed after that.
        let last = world.journal.last().unwrap();
        again += usize::from(matches!(last.action, Action::Fold(_)));
    }
    assert!(again > 3, "{again}");
}

fn two() -> Desk {
    let plan = |name| w(Role::Popup, name).offers(&["Free", "Team"]);
    let widgets = vec![w(Role::Window, "Form"), plan("Plan"), plan("Period")];
    let mut desk = Desk::new(vec![FakeApp::new(1, "Form", widgets)]);
    desk.caller = common::known(Caller::at(Level::Full));
    desk
}

/// Both had closed, and come up again just before the answer.
#[test]
fn every_list_that_comes_up_once_more_is_closed() {
    let steps = [("click", "Plan", ""), ("click", "Period", "")];
    let first = two();
    let _ = first.does(&steps);
    let end = first.fake.world().now.0;
    let desk = two();
    for list in [2, 3] {
        desk.fake.world().by_itself(1, end - Duration::from_millis(10), Does::Unfold(list));
    }
    let text = desk.does(&steps).text;
    let world = desk.fake.world();
    assert!(world.now.0 > end && !world.apps[0].widgets.iter().any(|w| w.open), "{text}");
    assert!(!text.contains(STAYS), "{text}");
}

/// Two that stay open: each is said of the step that opened it.
#[test]
fn every_list_that_stays_open_is_told() {
    let steps = [("click", "Plan", ""), ("click", "Period", "")];
    let opens = |e: &Entry| matches!(&e.action, Action::Unfold(c) if c.label == "Period");
    // Whatever closes one gets lost. Which action opens the second is seen by trying.
    let first = two();
    first.fake.world().twists.extend((2..99).map(|n| (n, Twist::Drop)));
    let _ = first.does(&steps);
    let second = first.fake.world().journal.iter().position(opens).unwrap() + 1;
    let desk = two();
    desk.fake.world().twists.extend((2..99).filter(|n| *n != second).map(|n| (n, Twist::Drop)));
    let text = desk.does(&steps).text;
    for step in ["1. ", "2. "] {
        assert!(text.lines().any(|l| l.starts_with(step) && l.contains(STAYS)), "{text}");
    }
}

/// Asked to close, it has its options load once more, and shows them again after the first quiet moment.
#[test]
fn a_list_that_loads_again_instead_of_closing_is_told() {
    // At the end, or before a step that is about something else.
    for steps in [&[("click", "Plan", "")][..], &[("click", "Plan", ""), ("click", "Go", "")]] {
        assert!(!plans(&["Free", "Team"]).does(steps).text.contains(STAYS));
        let desk = plans(&["Free", "Team"]);
        desk.fake.world().apps[0].widgets[1].reloads = true;
        let text = desk.does(steps).text;
        let first = text.lines().find(|l| l.starts_with("1. ")).unwrap();
        assert!(first.contains(STAYS) && text.matches(STAYS).count() == 1, "{text}");
        // The answer comes when they are there, so the next step finds them.
        assert!(!desk.fake.world().apps[0].widgets[1].empty, "{text}");
        let text = desk.does(&[("choose", "Plan", "Team")]).text;
        assert!(text.contains("1. confirmed: choose \"Plan\"."), "{text}");
    }
}

/// The window says "Loading…" of something else as well, so that the list says it too is only seen by counting.
#[test]
fn a_list_that_loads_again_is_told_beside_something_else_that_loads() {
    let desk = plans(&["Free", "Team"]);
    {
        let widgets = &mut desk.fake.world().apps[0].widgets;
        widgets[1].reloads = true;
        widgets[2].control.value = "Loading…".into();
        widgets[2].control.label.clear();
    }
    let text = desk.does(&[("click", "Plan", "")]).text;
    assert!(text.contains(STAYS) && !desk.fake.world().apps[0].widgets[1].empty, "{text}");
}

/// Nothing was opened, because of their key. Then they open that list themselves, and it is theirs.
#[test]
fn a_list_that_we_never_opened_isnt_closed() {
    let desk = plans(&["Free", "Team"]);
    {
        let mut world = desk.fake.world();
        // It takes the keyboard, so it is only opened once they are still.
        world.apps[0].widgets[1].grabs = true;
        world.busy.push((Moment::default(), Moment(Duration::from_millis(400))));
        world.by_itself(1, Duration::from_millis(300), Does::Heard(What::KeyWent));
        world.by_itself(1, Duration::from_millis(350), Does::Unfold(2));
    }
    let out = desk.does(&[("choose", "Plan", "Team")]);
    let world = desk.fake.world();
    assert!(world.journal.is_empty() && world.apps[0].widgets[1].open, "{}", out.text);
    assert!(out.failed && !out.text.contains("list of options"), "{}", out.text);
}

#[test]
fn a_list_that_cant_be_closed_is_told() {
    for (steps, step) in [
        (&[("click", "Plan", "")][..], 1),
        (&[("choose", "Plan", "Gold")], 1),
        // It is said of the step that opened it.
        (&[("click", "Plan", ""), ("wait", "Ready", "1")], 1),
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
    // Nor can it be told of an app that hangs from then on.
    let desk = plans(&["Free", "Team"]);
    desk.fake.world().by_itself(1, Duration::from_millis(300), Does::Nap(60_000));
    let text = desk.does(&[("click", "Plan", ""), ("wait", "Nothing", "2")]).text;
    let line = text.lines().find(|l| l.starts_with("1. ")).unwrap();
    assert!(line.ends_with("Its list of options may still be open.") && !text.contains(STAYS), "{text}");
    // Nor of one that hangs before any option has come.
    let desk = plans(&[]);
    desk.fake.world().by_itself(1, Duration::from_millis(1_500), Does::Nap(60_000));
    let text = desk.does(&[("choose", "Plan", "Team")]).text;
    assert!(text.contains("Its list of options may still be open."), "{text}");
    // One that closes is nothing to speak of.
    let desk = plans(&["Free", "Team"]);
    let text = desk.does(&[("click", "Plan", ""), ("choose", "Plan", "Team")]).text;
    assert!(text.starts_with("2 steps, all confirmed.") && !text.contains(STAYS), "{text}");
}
