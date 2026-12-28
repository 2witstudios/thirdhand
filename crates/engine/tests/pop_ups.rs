//! A list of options that takes the keyboard is opened in a pause of the person's: a whole one, or in the end a short one,
//! and then the answer says that something of theirs may have been lost.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::time::Duration;

use common::{Desk, confirmed};
use engine::Call;
use engine::rules::{Caller, Level};
use hands::fake::{ELSEWHERE, Manner, apps};
use hands::{Hands, Moment, Role};

const LOST: &str = "A key or a Copy of theirs may have been lost";

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Its list opens only in front, and what is in it can be chosen from behind.
fn desk() -> Desk {
    let mut form = apps::form(1);
    form.manner = Manner::Handled;
    let plan = form.widgets.iter_mut().find(|w| w.control.role == Role::Popup).unwrap();
    plan.shy = true;
    let mut desk = Desk::new(vec![form, apps::settings(2)]);
    desk.caller = Caller::at(Level::Full);
    desk
}

/// They type for a minute, and pause for so long once a second.
fn types(desk: &Desk, pause: u64) {
    let from = desk.fake.now().0;
    let busy = (0..60).map(|n| (Moment(from + ms(n * 1_000)), Moment(from + ms((n + 1) * 1_000 - pause))));
    desk.fake.world().busy.extend(busy);
}

const CHOOSE: (&str, &str, &str) = ("choose", "Plan", "Team");

#[test]
fn a_whole_pause_is_waited_for_and_nothing_is_said() {
    let desk = desk();
    let until = desk.fake.now() + ms(5_000);
    desk.fake.world().busy.push((Moment::default(), until));
    let out = desk.does(&[CHOOSE]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    assert!(!out.text.contains(LOST), "{}", out.text);
    assert!(desk.fake.world().borrowed[0].0 >= until + ms(1_000));
}

#[test]
fn after_ten_seconds_a_short_pause_will_do_and_the_answer_says_so() {
    for pause in [360, 400, 900] {
        let desk = desk();
        types(&desk, pause);
        let out = desk.does(&[CHOOSE]);
        let asked = desk.fake.world().borrowed[0].0.0;
        assert!(asked > ms(10_000) && asked < ms(11_500), "{pause}: {asked:?}");
        assert!(out.text.contains(LOST), "{pause}: {}", out.text);
        assert_eq!(desk.fake.world().front, Some(ELSEWHERE));
    }
}

#[test]
fn without_one_it_is_not_opened_and_the_answer_says_why() {
    for pause in [0, 200, 340] {
        let desk = desk();
        types(&desk, pause);
        let out = desk.does(&[CHOOSE]);
        assert!(
            out.failed && out.text.contains("the person is busy at the computer"),
            "{pause}: {}",
            out.text
        );
        assert!(!out.text.contains(LOST) && desk.fake.world().borrowed.is_empty(), "{pause}: {}", out.text);
        let now = desk.fake.now().0;
        assert!(now >= ms(20_000) && now < ms(20_500), "{pause}: {now:?}");
    }
}

#[test]
fn nothing_else_is_done_in_a_short_pause() {
    for step in [("press", "cmd+s", ""), ("front", "", "")] {
        let desk = desk();
        types(&desk, 900);
        let out = desk.does(&[step]);
        assert!(out.failed && desk.fake.world().borrowed.is_empty(), "{step:?}: {}", out.text);
        assert!(desk.fake.now().0 < ms(10_500), "{step:?}: {:?}", desk.fake.now());
    }
}

/// They go on just as the list opens. The front is back in time, no list stays over their work, and the answer says it.
#[test]
fn a_key_while_the_list_is_open_is_told_and_leaves_nothing_behind() {
    for (pause, slow) in [(351, 0), (355, 0), (360, 40), (400, 40), (400, 100)] {
        let desk = desk();
        types(&desk, pause);
        desk.fake.world().sluggish = slow;
        let out = desk.does(&[CHOOSE]);
        assert!(out.text.contains(LOST), "{pause} {slow}: {}", out.text);
        assert_eq!(confirmed(&out), 1, "{pause} {slow}: {}", out.text);
        let world = desk.fake.world();
        assert_eq!(world.front, Some(ELSEWHERE), "{pause} {slow}");
        let (at, took) = world.borrowed[0];
        assert!(took <= ms(250), "{pause} {slow}: {took:?}");
        // They did go on while it was open.
        assert!(world.busy.iter().any(|(from, _)| *from >= at && *from <= at + took), "{pause} {slow}");
        assert!(world.apps[0].widgets.iter().all(|w| !w.open), "{pause} {slow}");
    }
}

/// In the wait for a whole pause and in the one for a short one.
#[test]
fn a_stop_ends_both_waits() {
    for at in [5_000, 15_000] {
        let desk = desk();
        types(&desk, 0);
        let stopped = || desk.fake.world().now.0 >= ms(at);
        let call = Call { cancelled: &stopped, ..desk.call() };
        let out = desk.engine.act(&call, "Form", &[common::step(CHOOSE)].into_iter().collect());
        let now = desk.fake.now().0;
        assert!(out.failed && now >= ms(at) && now < ms(at + 100), "{at}: {now:?} {}", out.text);
        assert!(desk.fake.world().borrowed.is_empty() && !out.text.contains(LOST), "{at}: {}", out.text);
    }
}

/// A shorter pause doesn't help if nothing can come in front anyway.
#[test]
fn it_is_not_waited_for_when_no_app_can_come() {
    let desk = desk();
    let _ = desk.fake.person();
    (desk.fake.world().front, desk.fake.world().asks) = (None, true);
    let out = desk.does(&[CHOOSE]);
    assert!(out.failed && out.text.contains("the system is asking the person something"), "{}", out.text);
    assert!(desk.fake.now().0 < ms(10_500), "{:?}", desk.fake.now());
}
