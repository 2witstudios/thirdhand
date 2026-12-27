//! What became of a click of the person's, as something opened over their window, is told.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::time::Duration;

use common::{Desk, confirmed};
use engine::rules::{Caller, Level};
use hands::fake::{Does, apps};
use hands::{Hands, What};

const LOST: &str = "A click of the person's went nowhere";
const UNWATCHED: &str = "The system didn't let thirdhand look after the person's clicks";

fn form() -> Desk {
    let mut desk = Desk::new(vec![apps::form(1), apps::settings(2)]);
    desk.caller = Caller::at(Level::Full);
    desk
}

fn heard(desk: &Desk, ms: u64, what: What) {
    desk.fake.world().by_itself(1, Duration::from_millis(ms), Does::Heard(what));
}

#[test]
fn a_click_that_went_nowhere_is_told_once_and_changes_no_receipt() {
    let steps = [("click", "Newsletter", ""), ("click", "Newsletter", "")];
    let without = form().does(&steps);
    assert!(!without.text.contains(LOST) && !without.text.contains(UNWATCHED), "{}", without.text);
    let desk = form();
    for ms in [0, 1, 2, 3] {
        heard(&desk, ms, What::ClickLost);
    }
    let out = desk.does(&steps);
    assert_eq!(out.text.matches(LOST).count(), 1, "{}", out.text);
    assert_eq!(confirmed(&out), confirmed(&without));
    // It is ours, and stands outside the app's words.
    assert!(out.text.find(LOST) < out.text.find("<window"), "{}", out.text);
    assert!(!desk.does(&steps).text.contains(LOST), "it was told");
}

/// The platform can know it only after the step has been proved, or after the call.
#[test]
fn it_is_told_whenever_it_is_heard_and_as_soon_as_it_can_be() {
    let steps = [("click", "Newsletter", "")];
    let (mut within, mut after) = (0, 0);
    for micros in (0..1_000).map(|n| n * 500) {
        let desk = form();
        let at = desk.fake.now() + Duration::from_micros(micros);
        desk.fake.world().by_itself(1, Duration::from_micros(micros), Does::Heard(What::ClickLost));
        let first = desk.does(&steps).text.matches(LOST).count();
        let heard = desk.fake.now() >= at;
        assert_eq!(first, usize::from(heard), "{micros}");
        desk.fake.pass(Duration::from_millis(100));
        let next = desk.does(&steps).text.matches(LOST).count();
        assert_eq!(first + next, 1, "{micros}");
        (within, after) = (within + first, after + next);
    }
    assert!(within > 5 && after > 5, "{within} {after}");
}

#[test]
fn clicks_that_nobody_could_look_after_are_told_as_that() {
    let desk = form();
    heard(&desk, 0, What::ClicksUnwatched);
    let out = desk.does(&[("click", "Newsletter", "")]);
    assert!(out.text.contains(UNWATCHED) && !out.text.contains(LOST), "{}", out.text);
}
