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

const LOST: &str =
    "A key or a Copy of theirs may have been lost, or a key may have chosen something in the list";
const BUSY: &str = "the person is busy at the computer";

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
    let until = desk.fake.now() + ms(1_500);
    desk.fake.world().busy.push((Moment::default(), until));
    let out = desk.does(&[CHOOSE]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    assert!(!out.text.contains(LOST), "{}", out.text);
    assert!(desk.fake.world().borrowed[0].0 >= until + ms(1_000));
}

#[test]
fn after_three_seconds_a_short_pause_will_do_and_the_answer_says_so() {
    for pause in [360, 400, 900] {
        let desk = desk();
        types(&desk, pause);
        let out = desk.does(&[CHOOSE]);
        let asked = desk.fake.world().borrowed[0].0.0;
        assert!(asked > ms(3_000) && asked < ms(4_500), "{pause}: {asked:?}");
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
        assert!(out.failed && out.text.contains(BUSY), "{pause}: {}", out.text);
        assert!(!out.text.contains(LOST) && desk.fake.world().borrowed.is_empty(), "{pause}: {}", out.text);
        let now = desk.fake.now().0;
        assert!(now >= ms(13_000) && now < ms(13_500), "{pause}: {now:?}");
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
    for at in [2_000, 8_000] {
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

/// They pause just long enough, and go on while the window is read. However often that happens the step waits for them
/// once, and says that it is them.
#[test]
fn a_step_waits_for_them_once_however_often_it_is_tried() {
    for (read, manner) in [(60, Manner::Handled), (100, Manner::Handled), (60, Manner::Quiet)] {
        let desk = desk();
        types(&desk, 400);
        {
            let mut world = desk.fake.world();
            (world.apps[0].lag, world.apps[0].manner) = (read, manner);
            world.thinks = 20;
        }
        let out = desk.does(&[CHOOSE]);
        assert!(out.text.contains(BUSY) && !out.text.contains("keeps changing"), "{read}: {}", out.text);
        let now = desk.fake.now().0;
        assert!(now >= ms(13_000) && now < ms(14_500), "{read}: {now:?}");
        assert!(desk.fake.world().borrowed.is_empty(), "{read}");
    }
}

/// What has taken the list's place meanwhile waits for a whole pause like everything else.
#[test]
fn only_a_list_is_opened_in_a_short_pause() {
    let desk = desk();
    types(&desk, 400);
    let turns_into_a_button = || {
        let mut world = desk.fake.world();
        if world.now.0 > ms(2_000) {
            world.apps[0].widgets.iter_mut().filter(|w| w.shy).for_each(|w| w.control.role = Role::Button);
        }
        false
    };
    let call = Call { cancelled: &turns_into_a_button, ..desk.call() };
    let out = desk.engine.act(&call, "Form", &[common::step(("click", "Plan", ""))].into_iter().collect());
    assert!(out.failed && out.text.contains(BUSY), "{}", out.text);
    let world = desk.fake.world();
    assert!(world.borrowed.is_empty() && world.journal.is_empty(), "{}", out.text);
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

/// They pause for a second, and go on while the window is read, when the first three seconds are over. The short pauses
/// that come after that are waited for all the same.
#[test]
fn a_whole_pause_that_ends_too_soon_leaves_the_time_for_a_short_one() {
    for from in (1_900..2_400).step_by(10) {
        let desk = desk();
        desk.fake.world().busy.push((Moment::default(), Moment(ms(from))));
        let again = (1..60).map(|n| from + 40 + n * 1_000);
        desk.fake.world().busy.extend(again.map(|at| (Moment(ms(at)), Moment(ms(at + 400)))));
        desk.fake.world().thinks = 20;
        let out = desk.does(&[CHOOSE]);
        assert_eq!(confirmed(&out), 1, "{from}: {}", out.text);
        let late = desk.fake.world().borrowed[0].0.0 > ms(from + 1_040);
        assert!(!late || out.text.contains(LOST), "{from}: {}", out.text);
    }
}

/// The platform looks at their hands once more just before it calls an app. If they have begun again, none was called:
/// that is no try, nothing was borrowed, and nothing is said of it.
#[test]
fn an_app_that_was_not_called_since_they_went_on_is_not_told_of() {
    const CALLED: &str = "was asked to come forward";
    for (step, most) in [(CHOOSE, 13_500), (("front", "", ""), 11_500)] {
        for (times, done) in [(1, 1), (4, 1), (1_000, 0)] {
            let desk = desk();
            desk.fake.world().resumes = times;
            let out = desk.does(&[step]);
            let world = desk.fake.world();
            let case = format!("{step:?} {times}: {}", out.text);
            assert_eq!((confirmed(&out), world.borrowed.len()), (done, done), "{case}");
            assert_eq!(out.text.contains(BUSY), done == 0, "{case}");
            assert!(!out.text.contains(CALLED) && !out.text.contains("keeps changing"), "{case}");
            assert!(world.now.0 < ms(most), "{case} {:?}", world.now);
            assert!(done == 1 || !out.text.contains(LOST), "{case}");
        }
    }
}
