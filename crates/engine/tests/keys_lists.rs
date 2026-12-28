//! A list of options that opens from behind and takes the person's keyboard: when it may, and what is heard of their keys.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::Desk;
use engine::receipt::Receipt;
use engine::rules::{Answer, Rule, Where};
use hands::fake::{Does, FakeApp, w};
use hands::{Action, Moment, Role, What};

const WENT: &str = "A key of the person's came while the app had the keyboard";

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// A list that opens from behind and takes the person's keyboard for that moment.
fn grabbing(shy: bool) -> Desk {
    let mut plan = w(Role::Popup, "Plan").offers(&["Free", "Team"]);
    (plan.grabs, plan.shy) = (true, shy);
    let desk = Desk::new(vec![FakeApp::new(1, "Form", vec![w(Role::Window, "Form"), plan])]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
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
    assert!(!text.contains("1. confirmed") && text.contains(&format!("In step 1: {WENT}")), "{text}");
    let world = desk.fake.world();
    assert!(!world.journal.iter().any(|e| matches!(e.action, Action::Pick { .. })), "{text}");
    assert!(!world.apps[0].widgets[1].open, "ours is closed all the same");
}

/// One that keeps the keyboard until it is closed. A key that comes just before that can be known only after it, and the
/// next step waits for that.
#[test]
fn a_key_is_heard_of_after_a_list_has_closed() {
    let keeping = || {
        let mut plan = w(Role::Popup, "Plan").offers(&["Free", "Team"]);
        (plan.grabs, plan.keeps) = (true, true);
        let send = w(Role::Button, "Send").does(vec![Does::Record("sent".into())]);
        let desk = Desk::new(vec![FakeApp::new(1, "Form", vec![w(Role::Window, "Form"), plan, send])]);
        desk.person.yes.store(true, Ordering::SeqCst);
        desk
    };
    for first in [vec![("choose", "Plan", "Team")], vec![("click", "Plan", ""), ("click", "Team", "")]] {
        let steps: Vec<_> = first.iter().copied().chain([("click", "Send", "")]).collect();
        let desk = keeping();
        let out = desk.does(&steps);
        assert!(!out.text.contains(WENT) && !out.failed, "{}", out.text);
        let journal = desk.fake.world().journal.clone();
        // The app hears of the choice after 20 ms, and closes its list 180 ms after that.
        let picked = journal.iter().find(|e| matches!(e.action, Action::Pick { .. })).unwrap().at;
        let closed = picked + ms(200);
        for before in [1, 5, 10, 15] {
            let desk = keeping();
            let at = Moment(closed.0 - ms(before));
            desk.fake.world().key_went(1, at, at + ms(20));
            let text = desk.does(&steps).text;
            let pressed = desk.fake.world().journal.iter().any(|e| matches!(e.action, Action::Press(_)));
            assert!(!pressed && text.contains(WENT), "{before}: {text}");
        }
    }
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
