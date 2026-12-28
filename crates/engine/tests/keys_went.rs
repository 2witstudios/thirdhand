//! While something of ours has the keyboard, a key of the person's can go to it. The receipt says so, and nothing more is done.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::Desk;
use engine::receipt::Receipt;
use engine::rules::{Caller, Level};
use hands::fake::{Does, FakeApp, apps, w};
use hands::{Action, Hands, Id, Moment, Role, What};

const WENT: &str = "A key of the person's came while the app had the keyboard, and may have typed or pressed something there. Check the window, and tell them.";
const STOPS: &str = "This wasn't done, because of the person's key that is told below.";
const NAME: (&str, &str, &str) = ("type", "Full name", "Ana");
const SAVE: (&str, &str, &str) = ("press", "cmd+s", "");

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// A form with the cursor in "Full name". Saving it works only in front.
fn form() -> Desk {
    let desk = Desk::new(vec![apps::form(1)]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.fake.world().apps[0].focus = Some(Id(1002));
    desk
}

/// The steps' answer if the person presses a key so long after the front was lent, and it does this in the app.
fn pressed(
    form: &dyn Fn() -> Desk,
    steps: &[(&str, &str, &str)],
    after: u64,
    does: &[Does],
) -> (Desk, String) {
    // The same steps on the same desktop lend it at the same time.
    let desk = form();
    let text = desk.does(steps).text;
    assert!(!text.contains(WENT), "{text}");
    let at = desk.fake.world().borrowed[0].0 + ms(after);
    let desk = form();
    {
        let mut world = desk.fake.world();
        world.busy.push((at, at));
        does.iter().for_each(|d| world.by_itself(1, at.0, d.clone()));
    }
    let text = desk.does(steps).text;
    (desk, text)
}

/// The receipt of a step.
fn line(text: &str, step: usize) -> &str {
    text.lines().find(|l| l.starts_with(&format!("{step}. "))).unwrap()
}

/// Whether it is told, once, and of this step.
fn told_of(text: &str, step: usize) -> bool {
    text.contains(&format!("In step {step}: {WENT}")) && text.matches(WENT).count() == 1
}

#[test]
fn a_key_that_went_to_a_field_is_told_and_the_call_stops() {
    // At any moment while the front is lent; the app may take a while to show it.
    let (mut done, mut undone) = (0, 0);
    for (after, shows) in (1..40).step_by(3).flat_map(|at| [(at, 0), (at, 60), (at, 300)]) {
        let key = Does::Later(shows, Box::new(Does::Say(3, "x".into())));
        let (desk, text) = pressed(&form, &[SAVE, ("click", "Continue", "")], after, &[key]);
        assert!(told_of(&text, 1), "{after} and {shows} ms: {text}");
        // That the window changed can be their "x". And if it was known before saving worked, nothing was saved.
        assert!(line(&text, 1).starts_with("1. SENT") || line(&text, 1).contains(STOPS), "{text}");
        assert!(!line(&text, 2).starts_with("2. confirmed"), "{text}");
        let world = desk.fake.world();
        assert!(world.journal.iter().all(|e| e.asked < world.keyed[0]), "{text}");
        let saved = world.journal.iter().any(|e| matches!(e.action, Action::Menu(_)));
        assert_eq!(saved, line(&text, 1).starts_with("1. SENT"), "{text}");
        (done, undone) = (done + usize::from(saved), undone + usize::from(!saved));
    }
    assert!(done > 5 && undone > 5, "{done} {undone}");
}

/// "The app was asked to come forward" is said only if it was.
#[test]
fn nothing_is_said_of_the_front_that_was_not_asked_for() {
    let desk = form();
    desk.does(&[SAVE]);
    let asked = desk.fake.world().asked[0];
    // Known in the very moment before it is asked.
    let desk = form();
    desk.fake.world().key_went(1, asked, asked);
    let out = desk.does(&[SAVE]);
    assert!(out.text.contains(STOPS) && desk.fake.world().asked.is_empty(), "{}", out.text);
    assert!(!out.text.contains("was asked to come forward") && out.borrowed.is_empty(), "{}", out.text);
}

/// What the window proves is done, whoever pressed what. But what a real key of ours seems to have done can be theirs.
#[test]
fn a_proved_step_stays_confirmed_unless_it_was_keys() {
    let shy = || {
        let desk = form();
        desk.fake.world().apps[0].widgets[1].shy = true;
        desk
    };
    let (_, text) = pressed(&shy, &[NAME, SAVE], 38, &[]);
    assert!(line(&text, 1).starts_with("1. confirmed") && told_of(&text, 1), "{text}");
    assert!(line(&text, 2).contains(STOPS), "{text}");

    let keys = || {
        let desk = form();
        let mut world = desk.fake.world();
        world.apps[0].items.clear();
        let name = &mut world.apps[0].widgets[1];
        (name.shy, name.knows.value, name.control.value) = (true, "Ana".into(), "Ana".into());
        drop(world);
        desk
    };
    let end = ("press", "backspace", "");
    let without = keys().does(&[end]);
    assert!(matches!(without.receipts[0], Receipt::Confirmed(_)), "{}", without.text);
    // Known at once, or only after the last step.
    for late in [0, 30, 60, 200] {
        let desk = keys();
        desk.fake.world().key = Some((38, late));
        let text = desk.does(&[end]).text;
        if told_of(&text, 1) {
            assert!(line(&text, 1).starts_with("1. SENT, NOT CONFIRMED"), "{late}: {text}");
        } else {
            assert!(late > 30 && !text.contains(WENT), "{late}: {text}");
        }
    }
}

/// A choice can be the doing of their key, also if it is the right one, and also if the key is known of only later.
#[test]
fn a_choice_is_not_sure_once_a_key_came() {
    let steps = [("choose", "Plan", "Team"), ("wait", "Ready", "1")];
    let form = || {
        let widgets = vec![
            w(Role::Window, "Form"),
            w(Role::Popup, "Plan").offers(&["Free", "Team"]),
            w(Role::Text, "Ready"),
        ];
        let desk = Desk::new(vec![FakeApp::new(1, "Form", widgets)]);
        desk.person.yes.store(true, Ordering::SeqCst);
        desk
    };
    let desk = form();
    let out = desk.does(&steps);
    assert_eq!(common::confirmed(&out), 2, "{}", out.text);
    let picks = |a: &Action| matches!(a, Action::Pick { .. });
    let at = desk.fake.world().journal.iter().find(|e| picks(&e.action)).unwrap().at;
    // The wait lasts for a second, and is over at once here: so some are known only after the last step.
    for (late, last) in [(1, false), (5, false), (1, true), (200, true)] {
        let desk = form();
        let known = at + ms(late);
        desk.fake.world().key_went(1, at, known);
        let text = desk.does(if last { &steps[..1] } else { &steps }).text;
        assert!(line(&text, 1).starts_with("1. SENT, NOT CONFIRMED") && told_of(&text, 1), "{late}: {text}");
    }
}

/// Measured: one key was known of only after 113 ms, when the next step can have begun.
#[test]
fn a_key_known_late_is_told_of_the_step_it_came_in() {
    let shy = || {
        let mut desk = form();
        desk.fake.world().apps[0].widgets[4].shy = true;
        desk.caller = common::known(Caller::at(Level::Full));
        desk
    };
    let steps =
        [("click", "Newsletter", ""), NAME, ("type", "Email", "ana@example.com"), ("click", "Continue", "")];
    let (mut later, mut below, mut next) = (0, 0, 0);
    for late in (0..400).step_by(5) {
        let desk = shy();
        desk.fake.world().key = Some((10, late));
        let text = desk.does(&steps).text;
        let known = desk.fake.world().keyed[0];
        let after = |e: &hands::fake::Entry| e.asked >= known;
        assert!(!desk.fake.world().journal.iter().any(after), "{late}: {text}");
        if text.contains(WENT) {
            assert!(told_of(&text, 1), "{late}: {text}");
            let stopped = text.contains(STOPS);
            (later, below) = (later + usize::from(stopped), below + usize::from(!stopped));
        } else {
            // Nobody could know of it yet, so the next call does nothing and tells it. The one after that goes on.
            desk.fake.pass(ms(late));
            let answer = desk.does(&steps[..1]).text;
            assert!(line(&answer, 1).contains(STOPS) && answer.contains(WENT), "{late}: {answer}");
            assert!(!desk.fake.world().journal.iter().any(after), "{late}: {answer}");
            let answer = desk.does(&steps[..1]).text;
            assert!(!answer.contains(STOPS) && !answer.contains(WENT), "{late}: {answer}");
            next += 1;
        }
    }
    assert!(later > 0 && below > 0 && next > 0, "{later} {below} {next}");
}

/// The window is read before the first step begins, and a key can come meanwhile. Then it is told of none, and any that
/// was confirmed by what changed can be its doing.
#[test]
fn a_key_from_before_the_first_step_is_told_as_well() {
    let (mut stopped, mut last) = (0, 0);
    for late in (0..1_200).step_by(5) {
        let desk = form();
        desk.fake.world().key_went(1, Moment(ms(0)), Moment(ms(late)));
        let text = desk.does(&[("click", "Newsletter", ""), NAME, SAVE, ("click", "Continue", "")]).text;
        if text.contains(WENT) {
            assert!(!text.contains("In step") && text.matches(WENT).count() == 1, "{late}: {text}");
            assert!(!text.contains("and the window changed."), "{late}: {text}");
            let stops = text.contains(STOPS);
            (stopped, last) = (stopped + usize::from(stops), last + usize::from(!stops));
        }
    }
    assert!(stopped > 0 && last > 0, "{stopped} {last}");
}

#[test]
fn nothing_is_said_without_a_key() {
    // The app changed its field by itself.
    let desk = form();
    desk.does(&[SAVE]);
    let at = desk.fake.world().borrowed[0].0 + ms(10);
    let desk = form();
    desk.fake.world().by_itself(1, at.0, Does::Say(2, "x".into()));
    let text = desk.does(&[SAVE]).text;
    assert!(!text.contains(WENT), "{text}");
}

/// An app that is the person's own has their keys anyway.
#[test]
fn what_they_type_in_their_own_app_is_no_slip() {
    for after in 1..40 {
        let desk = form();
        {
            let mut world = desk.fake.world();
            (world.front, world.clicked) = (Some(1), Some(Moment::default()));
            let at = world.now + ms(after);
            world.busy.push((at, at));
        }
        let text = desk.does(&[("front", "", "")]).text;
        assert!(text.contains("confirmed") && !text.contains(WENT), "{after}: {text}");
    }
}

/// The platform can know it only later: then nothing more is done from there on, or the next answer tells it.
#[test]
fn it_counts_whenever_it_is_heard() {
    let steps = [("click", "Newsletter", ""), NAME, ("click", "Continue", "")];
    let (mut stopped, mut after) = (0, 0);
    for at in (0..1_200).step_by(7) {
        let desk = form();
        desk.fake.world().by_itself(1, ms(at), Does::Heard(What::KeyWent));
        let first = desk.does(&steps).text;
        let journal = desk.fake.world().journal.clone();
        let late = |e: &hands::fake::Entry| e.asked.0 >= ms(at) && !matches!(e.action, Action::Fold(_));
        assert!(!journal.iter().any(late), "{at}: {first}");
        desk.fake.pass(ms(1_500));
        let next = desk.does(&[("click", "Newsletter", "")]).text;
        assert_eq!(first.matches(WENT).count() + next.matches(WENT).count(), 1, "{at}: {first}\n{next}");
        assert_eq!(next.contains(STOPS), next.contains(WENT), "{at}: {next}");
        (stopped, after) = (stopped + usize::from(first.contains(STOPS)), after + next.matches(WENT).count());
    }
    assert!(stopped > 5 && after > 5, "{stopped} {after}");
}

/// Whatever else is said before it: also when most steps have a line of their own.
#[test]
fn it_is_told_in_a_very_long_answer_too() {
    let sent = || {
        let desk = form();
        // Shows the text, and doesn't tell its app: each such step needs a look.
        desk.fake.world().apps[0].widgets[2].echoes = true;
        desk
    };
    let steps: Vec<_> = [("type", "Email", "x"); 150].into_iter().chain([SAVE]).collect();
    let (_, text) = pressed(&sent, &steps, 2, &[]);
    assert!(text.contains("NOT confirmed: steps ") && told_of(&text, 151), "{text}");
}

/// One that is told by an earlier call's key isn't pushed out by the next, and an answer that nobody reads tells nothing.
#[test]
fn no_key_is_lost_on_the_way() {
    let known = |desk: &Desk, at: u64| desk.fake.world().key_went(1, Moment(ms(at)), Moment(ms(at)));
    let desk = form();
    known(&desk, 0);
    known(&desk, 1);
    let cancelled = engine::Call { cancelled: &|| desk.fake.now() > Moment(ms(2)), ..desk.call() };
    let out =
        desk.engine.act(&cancelled, "Form", &serde_json::json!([{"do": "click", "target": "Newsletter"}]));
    assert!(out.failed && !out.text.contains(WENT), "{}", out.text);
    let text = desk.does(&[("click", "Newsletter", "")]).text;
    assert!(line(&text, 1).contains(STOPS) && text.matches(WENT).count() == 1, "{text}");

    // Only looking tells it as well, and goes on.
    let desk = form();
    known(&desk, 0);
    let text = desk.engine.look(&desk.call(), Some("Form"), None, None).text;
    assert!(text.contains(WENT) && text.contains("Newsletter"), "{text}");
    assert!(desk.does(&[("click", "Newsletter", "")]).text.contains("1. confirmed"));

    // A key can be what ended the app, and then that is heard at the same moment.
    let desk = form();
    desk.fake.world().by_itself(1, ms(5), Does::Quit);
    known(&desk, 5);
    let text = desk.does(&[("wait", "Nothing", "1")]).text;
    assert!(text.contains(WENT), "{text}");
}

/// Two copies of an app can be worked in at once, and the answer of one tells what was heard in either. That takes nothing
/// from the call that heard it.
#[test]
fn another_copy_of_the_app_may_have_told_it() {
    let copy = |run, name: &str| {
        let widgets = vec![w(Role::Window, "Form"), w(Role::Text, "Wait"), w(Role::Checkbox, "Newsletter")];
        let mut app = FakeApp::new(run, "Form", widgets);
        app.app.name = name.into();
        app
    };
    let desk = Desk::new(vec![copy(1, "Form"), copy(2, "Other")]);
    desk.fake.world().key_went(1, Moment(ms(1)), Moment(ms(700)));
    desk.fake.world().by_itself(1, ms(900), Does::Say(2, "Soon".into()));
    let looked = AtomicBool::new(false);
    let meanwhile = || {
        if desk.fake.now() > Moment(ms(750)) && !looked.swap(true, Ordering::SeqCst) {
            let text = desk.engine.look(&desk.call(), Some("Other"), None, None).text;
            assert!(text.contains(WENT), "{text}");
        }
        false
    };
    let call = engine::Call { cancelled: &meanwhile, ..desk.call() };
    let steps = serde_json::json!([{"do": "wait", "target": "Soon", "seconds": 2}, {"do": "click", "target": "Newsletter"}]);
    let text = desk.engine.act(&call, "Form", &steps).text;
    assert!(looked.load(Ordering::SeqCst) && line(&text, 2).contains(STOPS) && told_of(&text, 1), "{text}");
}

/// Reading a menu can open it, and it would have their next key.
#[test]
fn no_menu_is_read_once_a_key_came() {
    let desk = form();
    desk.does(&[("wait", "Continue", "1"), ("menu", "File > Save", "")]);
    let at = desk.fake.world().menus[0];
    let desk = form();
    desk.fake.world().key_went(1, at, at);
    let text = desk.does(&[("wait", "Continue", "1"), ("menu", "File > Save", "")]).text;
    assert!(desk.fake.world().menus.is_empty() && line(&text, 2).contains(STOPS), "{text}");
}
