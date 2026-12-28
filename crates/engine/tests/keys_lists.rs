//! A list of options that opens from behind and takes the person's keyboard: when it may, and what is heard of their keys.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::Desk;
use engine::receipt::Receipt;
use engine::rules::{Answer, Rule, Where};
use hands::fake::{Does, FakeApp, Twist, w};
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
    let keeping = |shy| {
        let mut plan = w(Role::Popup, "Plan").offers(&["Free", "Team"]);
        (plan.grabs, plan.keeps, plan.shy) = (true, true, shy);
        let send = w(Role::Button, "Send").does(vec![Does::Record("sent".into())]);
        let desk = Desk::new(vec![FakeApp::new(1, "Form", vec![w(Role::Window, "Form"), plan, send])]);
        desk.person.yes.store(true, Ordering::SeqCst);
        desk
    };
    let (choose, click) = ([("choose", "Plan", "Team")], [("click", "Plan", ""), ("click", "Team", "")]);
    // From behind, and one that has to be opened in front.
    for (first, shy) in [(&choose[..], false), (&click, false), (&choose, true), (&click, true)] {
        let steps: Vec<_> = first.iter().copied().chain([("click", "Send", "")]).collect();
        let desk = keeping(shy);
        let out = desk.does(&steps);
        assert!(!out.text.contains(WENT) && !out.failed, "{}", out.text);
        let journal = desk.fake.world().journal.clone();
        // The app hears of the choice after 20 ms, and closes its list 180 ms after that.
        let picked = journal.iter().find(|e| matches!(e.action, Action::Pick { .. })).unwrap().at;
        let closed = picked + ms(200);
        for before in [1, 5, 10, 15] {
            let desk = keeping(shy);
            let at = Moment(closed.0 - ms(before));
            desk.fake.world().key_went(1, at, at + ms(20));
            let text = desk.does(&steps).text;
            let pressed = desk.fake.world().journal.iter().any(|e| matches!(e.action, Action::Press(_)));
            assert!(!pressed && text.contains(WENT), "{before}: {text}");
        }
    }
}

/// After a `front` step too: whatever is known of a key, what we opened is closed, and from behind.
#[test]
fn a_list_of_ours_is_closed_after_a_front_step_though_a_key_came() {
    let steps = [("front", "", ""), ("choose", "Plan", "Team")];
    let open = |desk: &Desk| desk.fake.world().apps[0].widgets[1].open;
    let desk = grabbing(false);
    desk.does(&steps);
    let at = desk.fake.world().journal[0].at;
    for after in 1..120 {
        let desk = grabbing(false);
        desk.fake.world().key_went(1, at, at + ms(after));
        let out = desk.does(&steps);
        assert!(out.text.contains(WENT) && !open(&desk), "{after}: {}", out.text);
    }
}

/// A list that takes long to come, and because of a key it isn't asked for again. If it shows by then, it is closed.
#[test]
fn a_late_list_is_closed_though_a_key_kept_us_from_asking_again() {
    let choose = [("choose", "Plan", "Team")];
    let slow = |ms| {
        let desk = grabbing(false);
        // Counted with the try that only said that it needs a pause.
        desk.fake.world().twists.insert(2, Twist::Delay(ms));
        desk
    };
    let desk = slow(60_000);
    desk.does(&choose);
    let (first, second) = {
        let world = desk.fake.world();
        (world.journal[0].at, world.journal[1].asked)
    };
    // Up to the millisecond before the second is refused.
    let last = second.since(first).as_millis() as u64;
    for after in last - 60..last {
        let desk = slow(after);
        desk.fake.world().key_went(1, first, Moment(second.0 - ms(10)));
        let text = desk.does(&choose).text;
        let world = desk.fake.world();
        assert!(text.contains(WENT) && !world.apps[0].widgets[1].open, "{after} of {last}: {text}");
    }
}

/// Nobody is asked about an option that isn't chosen any more.
#[test]
fn nobody_is_asked_about_what_a_key_has_stopped() {
    let desk = || {
        let mut folder = w(Role::Popup, "Folder").offers(&["Inbox", "Delete account"]);
        folder.grabs = true;
        let desk = Desk::new(vec![FakeApp::new(1, "Form", vec![w(Role::Window, "Form"), folder])]);
        desk.person.yes.store(true, Ordering::SeqCst);
        desk
    };
    let steps = [("choose", "Folder", "Delete account")];
    let without = desk();
    without.does(&steps);
    assert_eq!(without.person.asked.lock().unwrap().len(), 1);
    let at = without.fake.world().journal[0].at;
    let desk = desk();
    desk.fake.world().key_went(1, at, at);
    let text = desk.does(&steps).text;
    assert!(text.contains(WENT) && desk.person.asked.lock().unwrap().is_empty(), "{text}");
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
