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
    for micros in (0..400).map(|n| n * 500) {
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

/// Neither stops the call or doubts anything: what was set is read back as always.
#[test]
fn a_field_left_unheard_and_a_list_left_open_are_told_once_and_change_no_receipt() {
    let steps = [("type", "Full name", "Ada"), ("click", "Newsletter", "")];
    let without = form().does(&steps);
    let desk = form();
    let all = [
        (
            What::LeaveUnheard,
            "The page may not have noticed that the field was left. If it checks or saves then, look",
        ),
        (What::ListLeftOpen, "A list of options that was opened here may still be open."),
    ];
    for (what, _) in all {
        heard(&desk, 0, what);
        heard(&desk, 1, what);
    }
    let (out, next) = (desk.does(&steps), desk.does(&steps));
    for (_, said) in all {
        assert_eq!(out.text.matches(said).count(), 1, "{}", out.text);
        assert!(!without.text.contains(said) && !next.text.contains(said), "{}", next.text);
    }
    assert_eq!(confirmed(&out), confirmed(&without));
    assert_eq!(confirmed(&out), 2, "{}", out.text);
}

/// It waits for an answer that tells it, also if what heard it gave none.
#[test]
fn a_look_tells_it_too_and_nothing_drops_it() {
    let look = |desk: &Desk, file| desk.engine.look(&desk.call(), Some("Form"), file, None).text;
    let desk = form();
    heard(&desk, 0, What::ClickLost);
    let text = look(&desk, None);
    assert!(text.starts_with(LOST) && !look(&desk, None).contains(LOST), "{text}");
    // While a file is opened, and as the app itself is.
    for (runs, file) in [(true, Some("/a/plan.txt")), (false, None)] {
        for ms in [0, 1, 5, 30, 200, 700] {
            let desk = form();
            desk.fake.world().apps[0].app.running = runs;
            heard(&desk, ms, What::ClickLost);
            let text = look(&desk, file);
            desk.fake.pass(Duration::from_secs(1));
            let next = look(&desk, None);
            assert_eq!(format!("{text}{next}").matches(LOST).count(), 1, "{ms} {text}");
        }
    }
    // The call that heard it failed.
    let desk = form();
    heard(&desk, 0, What::ClickLost);
    let out = desk.engine.act(
        &engine::Call { cancelled: &|| desk.fake.now() > hands::Moment::default(), ..desk.call() },
        "Form",
        &serde_json::json!([{"do": "click", "target": "Newsletter"}]),
    );
    assert!(out.failed, "{}", out.text);
    let next = look(&desk, None);
    assert_eq!(format!("{}{next}", out.text).matches(LOST).count(), 1, "{} {next}", out.text);
    // Another app's isn't told here.
    let desk = form();
    for does in [Does::Heard(What::ClickLost), Does::Nap(20_000)] {
        desk.fake.world().by_itself(2, Duration::ZERO, does);
    }
    desk.fake.pass(Duration::from_millis(1));
    let settings = || desk.engine.look(&desk.call(), Some("Settings"), None, None);
    let failed = settings();
    // An answer that is an error tells it as well.
    assert!(
        failed.failed && failed.text.contains(LOST) && !look(&desk, None).contains(LOST),
        "{}",
        failed.text
    );
    desk.fake.pass(Duration::from_secs(20));
    assert!(!settings().text.contains(LOST));
}
