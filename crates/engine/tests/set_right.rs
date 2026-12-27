//! A form that puts back what was chosen: what a call filled in is set right before it is sent off, or
//! nothing is sent. And a mistake of our own never keeps the front from the person.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use common::{Desk, confirmed};
use engine::Call;
use hands::Action;
use hands::fake::{Does, Mischief, Twist, apps};
use serde_json::json;

/// Contacts, where typing an address resets the name and the team, once.
fn forgetful() -> Desk {
    let desk = Desk::new(vec![apps::contacts(1)]);
    desk.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
    let resets = vec![Does::Say(2, String::new()), Does::Say(4, "Sales".into())];
    desk.fake.world().apps[0].widgets[2].does = resets;
    desk
}

const STEPS: [(&str, &str, &str); 4] = [
    ("choose", "Team", "Support"),
    ("type", "Name", "Ana"),
    ("type", "Email", "ana@example.com"),
    ("click", "Add contact", ""),
];

/// What the fields showed when they were last read before "Add contact" was pressed, if it was.
fn shown_at_the_press(desk: &Desk) -> Option<Vec<String>> {
    let world = desk.fake.world();
    let adds = |a: &Action| matches!(a, Action::Press(c) if c.label == "Add contact");
    let press = world.journal.iter().find(|e| adds(&e.action))?;
    let read = world.history.iter().rev().find(|s| s.at <= press.at)?;
    let fields = ["Name", "Email", "Team"];
    Some(fields.map(|f| read.controls.iter().find(|c| c.label == f).unwrap().value.clone()).into())
}

#[test]
fn everything_that_was_reset_is_set_right_before_it_is_sent_off() {
    let desk = forgetful();
    let out = desk.does(&STEPS);
    assert_eq!(confirmed(&out), 4, "{}", out.text);
    assert_eq!(desk.record(), ["Ana|ana@example.com|Support"], "{}", out.text);
}

#[test]
fn a_choice_that_cannot_be_set_right_ends_the_call_and_nothing_is_sent() {
    let mut kept_back = 0;
    let twists = || (0..400).step_by(10).map(Twist::Revert).chain([Twist::Drop]);
    for (nth, twist) in (1..16).flat_map(|nth| twists().map(move |t| (nth, t))) {
        let desk = forgetful();
        desk.fake.world().suffer(1, &Mischief::Act(nth, twist.clone()));
        let out = desk.does(&STEPS);
        if let Some(shown) = shown_at_the_press(&desk) {
            assert_eq!(shown, ["Ana", "ana@example.com", "Support"], "{nth}, {twist:?}:\n{}", out.text);
        }
        kept_back += usize::from(out.text.contains("filled in has changed since, so this wasn't done"));
    }
    assert!(kept_back > 0, "nothing that went wrong mattered");
}

#[test]
fn a_panic_in_front_gives_the_front_back() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
    let steps = json!([{"do": "press", "target": "cmd+s"}]);
    let fails = || {
        let lent = desk.fake.world().is_lent();
        assert!(!lent, "a mistake of our own, with the front borrowed");
        false
    };
    let call = Call { cancelled: &fails, ..desk.call() };
    assert!(catch_unwind(AssertUnwindSafe(|| desk.engine.act(&call, "Form", &steps))).is_err());
    let front = || {
        let world = desk.fake.world();
        (world.front, world.is_lent())
    };
    assert_eq!(front(), (Some(99), false));
    // Neither the app nor the front is taken for good.
    let out = desk.act("Form", &steps);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    assert_eq!(front(), (Some(99), false));
}
