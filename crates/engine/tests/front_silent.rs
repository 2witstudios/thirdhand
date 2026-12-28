//! An app that says nothing for a while once it is in front, on a platform that knows of it: the time in front counts from
//! its first answer, and ends half a second after it was asked to come.

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::{Desk, confirmed};
use engine::front::Back;
use engine::{Limits, Outcome};
use hands::fake::{Does, apps};

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// A window to save, and a person who says yes.
fn form() -> Desk {
    let desk = Desk::new(vec![apps::form(1), apps::settings(2)]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

/// A step that works only in front, in an app that is silent for so long, on a platform that says it can be.
fn saves(app: u64, platform: u64, key: Option<u64>) -> (Desk, Outcome) {
    let desk = form();
    {
        let mut world = desk.fake.world();
        (world.silent, world.silence) = (app, platform);
        world.key = key.map(|at| (at, 0));
    }
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(out.borrowed.iter().all(|b| b.back == Back::Returned), "{}", out.text);
    (desk, out)
}

#[test]
fn its_time_counts_from_the_first_answer() {
    for silent in (0..=400).step_by(40) {
        let (desk, out) = saves(silent, 250, None);
        assert_eq!(confirmed(&out), 1, "{silent} ms: {}", out.text);
        let took = out.borrowed[0].took;
        assert!(took >= ms(silent) && took <= ms(silent) + Limits::default().borrow, "{silent} ms: {took:?}");
        assert_eq!(desk.fake.world().borrowed.len(), 1);
        let said = format!("The app was slow to answer, and in front for {} ms.", took.as_millis());
        assert_eq!(out.text.contains(&said), took > Limits::default().borrow, "{}", out.text);
        assert_eq!(out.text.contains("slow to answer"), took > Limits::default().borrow, "{}", out.text);
    }
}

#[test]
fn an_app_that_answers_at_once_and_then_hangs_has_no_more_time() {
    let desk = form();
    desk.fake.world().silence = 250;
    desk.fake.world().coming.push(Does::Nap(5_000));
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(
        out.failed && out.borrowed[0].took <= Limits::default().borrow,
        "{}: {:?}",
        out.text,
        out.borrowed
    );
}

#[test]
fn half_a_second_is_the_end() {
    for (silent, platform) in [(430, 250), (600, 250), (5_000, 250), (600, 100_000)] {
        let (desk, out) = saves(silent, platform, None);
        let world = desk.fake.world();
        assert!(!world.journal.iter().any(|e| matches!(e.action, hands::Action::Keys(..))), "{silent} ms");
        assert!(out.text.contains("The app didn't come forward in time."), "{}", out.text);
        assert!(out.borrowed[0].took <= ms(500), "{silent} ms: {:?}", out.borrowed);
        assert!(out.borrowed[0].took > ms(400), "{silent} ms: {:?}", out.borrowed);
    }
}

#[test]
fn a_platform_that_knows_of_none_has_no_more_time() {
    for silent in [0, 100, 180, 200, 5_000] {
        let (_, out) = saves(silent, 0, None);
        assert!(out.borrowed[0].took <= Limits::default().borrow, "{silent} ms: {:?}", out.borrowed);
        assert_eq!(confirmed(&out), usize::from(silent <= 100), "{silent} ms: {}", out.text);
    }
}

#[test]
fn a_key_of_theirs_in_the_silence_ends_it() {
    let (desk, out) = saves(200, 250, Some(60));
    let world = desk.fake.world();
    assert!(!world.journal.iter().any(|e| matches!(e.action, hands::Action::Keys(..))), "{}", out.text);
    assert!(out.text.contains("A key of the person's came while"), "{}", out.text);
    assert!(out.borrowed[0].took < ms(150), "{:?}", out.borrowed);
}
