//! While the computer is locked nothing is read, done or asked, not even whether an agent may use an app. If the lock comes while
//! a question is open, that ends with the same words.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};

use common::{Desk, step};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Outcome};
use hands::fake::{Does, FakeApp, World, apps, w};
use hands::{Action, Role};
use serde_json::{Value, json};

const LOCKED: &str = "The computer is locked.";

/// A desk with a person who says yes to everything.
fn desk() -> Desk {
    let did = |what: &str| vec![Does::Record(what.into())];
    let button = |name: &str| w(Role::Button, name).does(did(name));
    let mut other = FakeApp::new(2, "Other", vec![button("Next")]);
    other.app.running = false;
    let desk = Desk::new(vec![FakeApp::new(1, "App", vec![button("Next"), button("Delete")]), other]);
    desk.person.yes.store(true, Ordering::SeqCst);
    // Without a rule: each app is asked about, and each step.
    Desk { caller: Caller::at(Level::Ask), ..desk }
}

fn asked(desk: &Desk) -> usize {
    desk.person.asked.lock().unwrap().len()
}

fn click(names: &[&str]) -> Value {
    names.iter().map(|name| step(("click", name, ""))).collect()
}

fn is_locked(out: &Outcome) {
    assert!(out.failed && out.text == LOCKED, "{}", out.text);
}

#[test]
fn behind_the_lock_nobody_is_asked_and_nothing_is_done() {
    let desk = desk();
    desk.fake.world().shut = Some(LOCKED);
    let look = |app| desk.engine.look(&desk.call(), app, None, None);
    is_locked(&look(Some("App")));
    is_locked(&look(Some("Other")));
    is_locked(&look(Some("Nobody's")));
    is_locked(&look(None));
    is_locked(&desk.act("App", &click(&["Delete"])));
    assert_eq!(asked(&desk), 0);
    assert!(desk.record().is_empty() && !desk.fake.world().apps[1].app.running);
    assert_eq!(desk.fake.world().reads, 0);

    // The same once it is unlocked: both are asked about, and it is done.
    desk.fake.world().shut = None;
    assert!(!desk.act("App", &click(&["Delete"])).failed);
    assert_eq!((asked(&desk), desk.record()), (2, vec!["Delete".to_owned()]));
}

/// Says yes to so many questions. The lock comes while the next one is open, and the yes to that comes after it.
struct Locks<'a>(&'a Desk, usize, AtomicUsize);

impl Ask for Locks<'_> {
    fn ask(&self, _: &Question, over: &dyn Fn() -> bool) -> Said {
        if self.2.fetch_add(1, Ordering::SeqCst) == self.1 {
            assert!(!over());
            self.0.fake.world().shut = Some(LOCKED);
            assert!(over(), "the question would stay open behind the lock");
        }
        Said::Once
    }
}

#[test]
fn a_lock_ends_the_question_that_is_open() {
    // Whether it may use an app that runs, or one that would be opened, and a step.
    for (app, before) in [("App", 0), ("Other", 0), ("App", 1)] {
        let desk = desk();
        let person = Locks(&desk, before, AtomicUsize::new(0));
        let call = Call { person: &person, ..desk.call() };
        let out = if app == "App" {
            desk.engine.act(&call, app, &click(&["Delete"]))
        } else {
            desk.engine.look(&call, Some(app), None, None)
        };
        assert!(out.failed && out.text.contains(LOCKED), "{app}, {before}: {}", out.text);
        assert_eq!(person.2.load(Ordering::SeqCst), before + 1, "{app}: asked again behind the lock");
        assert!(desk.record().is_empty() && !desk.fake.world().apps[1].app.running, "{app}, {before}");
    }
}

#[test]
fn a_lock_between_two_steps_leaves_the_second_undone() {
    let desk = desk();
    let locks = || {
        if !desk.record().is_empty() {
            desk.fake.world().shut = Some(LOCKED);
        }
        false
    };
    let caller = Caller::at(Level::Full);
    let call = Call { caller, cancelled: &locks, ..desk.call() };
    let out = desk.engine.act(&call, "App", &json!(click(&["Next", "Delete"])));
    assert!(out.failed && out.text.contains(LOCKED), "{}", out.text);
    assert_eq!((desk.record(), asked(&desk)), (vec!["Next".to_owned()], 0), "{}", out.text);
}

/// Does these steps with the lock coming at that moment, if it comes. What was done by then has to be all.
fn locked_once(
    now: &dyn Fn(&World) -> bool,
    desk: &Desk,
    steps: &[(&str, &str, &str)],
) -> Option<(Outcome, Vec<Action>)> {
    let locks = || {
        let mut world = desk.fake.world();
        if world.shut.is_none() && now(&world) {
            world.shut = Some(LOCKED);
            world.date = i64::try_from(world.journal.len()).unwrap();
        }
        false
    };
    let app = desk.fake.world().apps[0].app.name.clone();
    let steps = steps.iter().map(|s| step(*s)).collect();
    let out = desk.engine.act(&Call { cancelled: &locks, ..desk.call() }, &app, &steps);
    let world = desk.fake.world();
    world.shut?;
    assert_eq!(world.journal.len() as i64, world.date, "after the lock:\n{}", out.text);
    assert!(!world.is_lent(), "the front stayed lent behind the lock");
    Some((out, world.journal.iter().map(|e| e.action.clone()).collect()))
}

/// A step can be several actions: a list is opened and an option is picked, and what an app forgot is filled in again.
#[test]
fn a_lock_between_two_actions_of_one_step_ends_it() {
    let steps = [
        ("choose", "Team", "Support"),
        ("type", "Name", "Ana"),
        ("type", "Email", "ana@example.com"),
        ("click", "Add contact", ""),
    ];
    let (mut in_a_list, mut again, mut names, mut n) = (0, 0, 0, 1);
    loop {
        let desk = Desk::new(vec![apps::contacts(1)]);
        desk.person.yes.store(true, Ordering::SeqCst);
        // Typing the address takes the name and the team away once, so both are filled in again before the last step.
        let forgets = vec![Does::Say(2, String::new()), Does::Say(4, "Sales".into())];
        desk.fake.world().apps[0].widgets[2].does = forgets;
        let Some((out, done)) = locked_once(&|w| w.journal.len() >= n, &desk, &steps) else { break };
        let added = done.iter().any(|a| matches!(a, Action::Press(c) if c.label == "Add contact"));
        if matches!(done.last(), Some(Action::Press(_))) {
            assert!(out.text.contains("It was done, but not seen"), "{n}: {}", out.text);
        }
        if !added {
            assert!(desk.record().is_empty(), "{n}: {}", out.text);
            assert!(out.failed && out.text.contains(LOCKED), "{n}: {}", out.text);
        }
        let wrote =
            |name| done.iter().filter(|a| matches!(a, Action::Write(c, _) if c.label == name)).count();
        if matches!(done.last(), Some(Action::Unfold(_))) {
            // After the address the list is opened to choose once more what the app forgot, for the last step.
            let (step, count) = if wrote("Email") > 0 {
                ("FAILED: click", &mut again)
            } else {
                ("FAILED: choose \"Team\"", &mut in_a_list)
            };
            *count += 1;
            assert!(out.text.contains(step), "{n}: {}", out.text);
        }
        names += usize::from(wrote("Name") > 1 && !added);
        n += 1;
    }
    assert!(in_a_list > 0 && again > 0 && names > 0, "none came in between: {in_a_list}, {again}, {names}");
}

/// The front is lent for a key, and goes back though the lock came.
#[test]
fn the_front_goes_back_behind_the_lock() {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.person.yes.store(true, Ordering::SeqCst);
    let steps = [("type", "Full name", "Ana"), ("press", "cmd+s", "")];
    let (out, _) = locked_once(&|w| w.is_lent(), &desk, &steps).unwrap();
    assert!(out.failed && out.text.contains(LOCKED), "{}", out.text);
    assert_eq!(desk.fake.world().front, Some(99), "{}", out.text);
}

/// The lock comes and goes while a question is open. It is over then, and the person's window with it.
#[test]
fn a_lock_that_is_gone_again_does_nothing_either() {
    struct Passes<'a>(&'a Desk, AtomicUsize);
    impl Ask for Passes<'_> {
        fn ask(&self, _: &Question, over: &dyn Fn() -> bool) -> Said {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.fake.world().shut = Some(LOCKED);
            assert!(over());
            self.0.fake.world().shut = None;
            Said::Nothing
        }
    }
    let desk = desk();
    let person = Passes(&desk, AtomicUsize::new(0));
    let out = desk.engine.act(&Call { person: &person, ..desk.call() }, "App", &click(&["Delete"]));
    assert!(out.failed && out.text.contains("didn't answer in time"), "{}", out.text);
    assert!(desk.record().is_empty() && person.1.load(Ordering::SeqCst) == 1);
}

#[test]
fn the_persons_stop_is_said_before_the_lock() {
    let desk = desk();
    desk.fake.world().shut = Some(LOCKED);
    desk.engine.stop(true);
    let out = desk.act("App", &click(&["Delete"]));
    assert_eq!(out.text, "Stopped by the person. Don't retry until they resume.");
}
