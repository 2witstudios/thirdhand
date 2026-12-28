//! While something of ours has the keyboard, a key of the person's can go to it. The receipt says so, and nothing more is done.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::Desk;
use engine::receipt::Receipt;
use engine::rules::{Answer, Caller, Level, Rule, Where};
use hands::fake::{Does, FakeApp, apps, w};
use hands::{Action, Id, Moment, Role, Tick, What};

const WENT: &str = "A key of the person's came while the app had the keyboard, and may have typed or pressed something there.";
const LISTED: &str = "What changed is listed below.";
const UNSEEN: &str = "What it did can't be seen.";
/// Said below the receipts, when it is known too late for one.
const LATE: &str = "A key of the person's came while something here had the keyboard";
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
    assert!(!text.contains(WENT) && !text.contains(LATE), "{text}");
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

#[test]
fn a_key_that_went_to_a_field_is_told_and_the_call_stops() {
    // At any moment while the front is lent; the app may take a while to show it.
    for (after, shows) in (1..40).step_by(3).flat_map(|at| [(at, 0), (at, 60), (at, 300)]) {
        let key = Does::Later(shows, Box::new(Does::Say(3, "x".into())));
        let steps = [SAVE, ("click", "Continue", "")];
        let (desk, text) = pressed(&form, &steps, after, &[key]);
        let first = line(&text, 1);
        assert!(first.contains(WENT) && first.contains(LISTED), "{after} and {shows} ms: {text}");
        assert!(text.contains("step 1: changed, and not by a step: textfield \"Email\" = \"x\""), "{text}");
        assert!(line(&text, 2).starts_with("2. not run"), "{text}");
        assert!(!text.contains(LATE), "told twice: {text}");
        let pressed = |a: &Action| matches!(a, Action::Press(_));
        assert!(!desk.fake.world().journal.iter().any(|e| pressed(&e.action)));
    }
}

#[test]
fn what_cannot_be_seen_is_not_passed_over() {
    for does in [vec![], vec![Does::Show(2, false)]] {
        let (_, text) = pressed(&form, &[SAVE], 10, &does);
        assert!(line(&text, 1).contains(WENT) && line(&text, 1).contains(UNSEEN), "{text}");
    }
    // In a password field nothing is seen, and nothing is said of what is in it.
    let secret = || {
        let widgets =
            vec![w(Role::Window, "Sign in"), w(Role::Field, "Password").secret(), w(Role::Button, "Go")];
        let mut app = FakeApp::new(1, "Sign in", widgets);
        app.widgets[2].shy = true;
        let desk = Desk::new(vec![app]);
        desk.person.yes.store(true, Ordering::SeqCst);
        desk
    };
    let (_, text) = pressed(&secret, &[("click", "Go", "")], 10, &[Does::Say(2, "hunter".into())]);
    assert!(line(&text, 1).contains(WENT) && !text.contains("hunter"), "{text}");
}

/// What the window proves is done, whoever pressed what. But what a real key of ours seems to have done can be theirs.
#[test]
fn a_proved_step_stays_confirmed_unless_it_was_keys() {
    let shy = || {
        let desk = form();
        desk.fake.world().apps[0].widgets[1].shy = true;
        desk
    };
    let (_, text) = pressed(&shy, &[NAME, SAVE], 10, &[]);
    assert!(line(&text, 1).starts_with("1. confirmed") && line(&text, 1).contains(WENT), "{text}");
    assert!(line(&text, 2).starts_with("2. not run"), "{text}");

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
    let (_, text) = pressed(&keys, &[end], 10, &[]);
    assert!(line(&text, 1).starts_with("1. SENT, NOT CONFIRMED") && line(&text, 1).contains(WENT), "{text}");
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
    for late in [1, 5] {
        let desk = form();
        desk.fake.world().by_itself(1, at.0 + ms(late), Does::Heard(What::KeyWent));
        let text = desk.does(&steps).text;
        assert!(
            line(&text, 1).starts_with("1. SENT, NOT CONFIRMED") && line(&text, 1).contains(WENT),
            "{text}"
        );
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
        let after = |e: &hands::fake::Entry| e.at > known;
        assert!(!desk.fake.world().journal.iter().any(after), "{late}: {text}");
        if text.contains(WENT) {
            assert!(line(&text, 1).contains(WENT) && text.matches(WENT).count() == 1, "{late}: {text}");
            later += usize::from(!line(&text, 2).starts_with("2. not run"));
        } else if text.contains(LATE) {
            below += 1;
        } else {
            // Nobody could know of it yet, so the next answer tells it.
            desk.fake.pass(ms(late));
            let answer = desk.does(&steps[..1]).text;
            assert!(answer.contains(LATE) && !answer.contains(WENT), "{late}: {answer}");
            next += 1;
        }
    }
    assert!(later > 0 && below > 0 && next > 0, "{later} {below} {next}");
}

/// The window is read before the first step begins, and a key can come meanwhile. Then it is told of the first.
#[test]
fn a_key_from_before_the_first_step_is_told_of_that_one() {
    let steps = [("click", "Newsletter", ""), NAME, SAVE, ("click", "Continue", "")];
    let (mut first, mut later, mut below) = (0, 0, 0);
    for late in (0..1_200).step_by(5) {
        let desk = form();
        desk.fake.world().key_went(1, Moment(ms(0)), Moment(ms(late)));
        let text = desk.does(&steps).text;
        if text.contains(WENT) {
            assert!(line(&text, 1).contains(WENT) && text.matches(WENT).count() == 1, "{late}: {text}");
            let second = !line(&text, 2).starts_with("2. not run");
            (first, later) = (first + usize::from(!second), later + usize::from(second));
        } else {
            below += 1;
        }
    }
    assert!(first > 0 && later > 0 && below > 0, "{first} {later} {below}");
}

/// Of a list that is open their key can choose another option, and then it isn't the step's.
#[test]
fn an_option_that_their_key_chose_is_not_ours() {
    let choose = [("choose", "Plan", "Team")];
    let desk = grabbing(false);
    desk.does(&choose);
    let at = desk.fake.world().journal[0].at + ms(5);
    let desk = grabbing(false);
    for does in [Does::Say(2, "Gold".into()), Does::Heard(What::KeyWent)] {
        desk.fake.world().by_itself(1, at.0, does);
    }
    let text = desk.does(&choose).text;
    assert!(!line(&text, 1).starts_with("1. confirmed") && line(&text, 1).contains(LISTED), "{text}");
    assert!(text.contains("changed, and not by a step: popupbutton \"Plan\" = \"Gold\""), "{text}");
    let world = desk.fake.world();
    assert!(!world.journal.iter().any(|e| matches!(e.action, Action::Pick { .. })), "{text}");
    assert!(!world.apps[0].widgets[1].open, "ours is closed all the same");
}

#[test]
fn a_box_that_a_space_ticked_is_told() {
    let (desk, text) = pressed(&form, &[SAVE], 10, &[Does::Flip(5)]);
    assert_eq!(desk.fake.world().apps[0].widgets[4].control.tick, Some(Tick::On));
    assert!(line(&text, 1).contains(LISTED), "{text}");
}

/// What a step filled in is known by how it left it, also when the page had something else there before.
#[test]
fn what_a_step_filled_in_is_no_change() {
    let steps = [NAME, ("front", "", "")];
    let (_, text) = pressed(&form, &steps, 2, &[]);
    assert!(line(&text, 2).contains(UNSEEN), "{text}");
    let (_, text) = pressed(&form, &steps, 2, &[Does::Say(2, "Anax".into())]);
    assert!(line(&text, 2).contains(LISTED) && !line(&text, 1).contains(WENT), "{text}");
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
    assert!(!text.contains(WENT) && !text.contains(LATE), "{text}");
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
        assert!(
            text.contains("confirmed") && !text.contains(WENT) && !text.contains(LATE),
            "{after}: {text}"
        );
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
        let late = journal.iter().filter(|e| e.at.0 > ms(at + 1) && !matches!(e.action, Action::Fold(_)));
        // It is heard when somebody next listens, which is before anything that comes with the next step.
        assert!(late.count() <= 1, "{at}: {first}");
        let told = first.matches(WENT).count() + first.matches(LATE).count();
        desk.fake.pass(ms(1_500));
        let next = desk.does(&[("click", "Newsletter", "")]).text;
        assert_eq!(told + next.matches(LATE).count(), 1, "{at}: {first}\n{next}");
        assert!(!next.contains(WENT), "one from before the call stops nothing: {next}");
        (stopped, after) =
            (stopped + usize::from(first.contains("not run")), after + next.matches(LATE).count());
    }
    assert!(stopped > 5 && after > 5, "{stopped} {after}");
}

/// Of a very long list the steps that went well are only counted, but for those of which there is more to say.
#[test]
fn it_is_told_in_a_very_long_answer_too() {
    let steps: Vec<_> = [("type", "Email", "x"); 150].into_iter().chain([("front", "", ""), SAVE]).collect();
    let (_, text) = pressed(&form, &steps, 2, &[]);
    assert!(text.contains("confirmed: steps 1-150."), "{text}");
    assert!(line(&text, 151).contains(WENT), "{text}");
}

/// A list that opens from behind and takes the person's keyboard for that moment.
fn grabbing(shy: bool) -> Desk {
    let mut plan = w(Role::Popup, "Plan").offers(&["Free", "Team"]);
    (plan.grabs, plan.shy) = (true, shy);
    let desk = Desk::new(vec![FakeApp::new(1, "Form", vec![w(Role::Window, "Form"), plan])]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

#[test]
fn what_takes_the_keyboard_waits_for_still_hands_and_lends_nothing() {
    let choose = [("choose", "Plan", "Team")];
    let desk = grabbing(false);
    desk.fake.world().busy.push((Moment::default(), Moment(ms(3_000))));
    let out = desk.does(&choose);
    assert!(matches!(out.receipts[0], Receipt::Confirmed(_)), "{}", out.text);
    assert!(out.borrowed.is_empty() && desk.fake.world().asked.is_empty());
    let opened = |a: &Action| matches!(a, Action::Unfold(_));
    let at = desk.fake.world().journal.iter().find(|e| opened(&e.action)).unwrap().at;
    assert!(at.0 >= ms(4_000), "{at:?}");

    // Never still: it says what it needs, and nothing was opened.
    let desk = grabbing(false);
    desk.fake.world().busy.push((Moment::default(), Moment(ms(60_000))));
    let text = desk.does(&choose).text;
    assert!(text.contains("It takes the keyboard for a moment, and the person is busy"), "{text}");
    assert!(desk.fake.world().journal.is_empty());

    // One that has to be in front as well gets there.
    let desk = grabbing(true);
    let out = desk.does(&choose);
    assert!(matches!(out.receipts[0], Receipt::Confirmed(_)) && !out.borrowed.is_empty(), "{}", out.text);
    // After a `front` step their hands were seen to be still as well.
    let out = grabbing(false).does(&[("front", "", ""), choose[0]]);
    assert_eq!(common::confirmed(&out), 2, "{}", out.text);
}

#[test]
fn the_rule_for_the_front_holds_for_the_keyboard() {
    let mut desk = grabbing(false);
    let never = common::allows("never", Some(engine::rules::What::Front), Where::AnyApp);
    desk.caller.layers[0].rules.push(Rule { answer: Answer::Never, ..never });
    let text = desk.does(&[("choose", "Plan", "Team")]).text;
    assert!(text.contains("1. REFUSED") && desk.fake.world().journal.is_empty(), "{text}");
}
