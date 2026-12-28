//! What is done from behind can bring an app forward all the same, above all starting it. Then the front goes back.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use common::{Desk, confirmed};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::{Call, Outcome};
use hands::fake::{Does, ELSEWHERE, apps};
use hands::{Hands, Moment, Who};
use serde_json::json;

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn desk() -> Desk {
    let mut desk = Desk::new(vec![apps::form(1), apps::settings(2)]);
    desk.caller = Caller::at(Level::Full);
    desk
}

/// The form isn't running yet.
fn closed() -> Desk {
    let desk = desk();
    desk.fake.world().apps[0].app.running = false;
    desk
}

fn open(desk: &Desk) -> Outcome {
    desk.engine.look(&desk.call(), Some("Form"), None, None)
}

fn is_theirs(desk: &Desk) -> bool {
    let front = desk.fake.person().front;
    (desk.fake.world().front, front.app, front.theirs) == (Some(ELSEWHERE), front.theirs, Some(ELSEWHERE))
}

fn clicks(desk: &Desk) {
    let now = desk.fake.now();
    desk.fake.world().clicked = Some(now);
}

#[test]
fn an_app_that_comes_forward_after_a_step_from_behind_goes_back_while_the_person_types() {
    for after in [0, 40, 300, 450] {
        let desk = desk();
        let now = desk.fake.now();
        desk.fake.world().busy.push((now, now + ms(60_000)));
        desk.fake.world().apps[0].widgets.iter_mut().for_each(|w| {
            w.does.push(Does::Later(after, Box::new(Does::ComeForward)));
        });
        let out = desk.does(&[("type", "Full name", "Ada")]);
        assert_eq!(confirmed(&out), 1, "{}", out.text);
        desk.fake.pass(ms(1_000));
        assert!(is_theirs(&desk), "{after} ms: {:?}", desk.fake.person());
        assert!(matches!(desk.fake.person().front.by, Who::Us(_)), "it did come");
        // It never was borrowed.
        assert!(out.borrowed.is_empty());
    }
}

#[test]
fn an_app_the_person_clicks_on_meanwhile_is_theirs() {
    let desk = desk();
    let out = desk.does(&[("type", "Full name", "Ada")]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    clicks(&desk);
    desk.fake.world().by_itself(1, ms(20), Does::ComeForward);
    desk.fake.pass(ms(100));
    assert_eq!(desk.fake.person().front.theirs, Some(1));
    assert_eq!(desk.fake.world().front, Some(1));
}

#[test]
fn an_app_that_is_started_and_comes_forward_goes_back() {
    // Measured on hosted Macs: 330 to 780 ms after it was asked.
    for (after, goes) in [(0, true), (330, true), (780, true), (2_900, true), (3_100, false)] {
        let desk = closed();
        // It comes by itself so long after the start, which is asked at once: nobody has touched anything.
        let start = desk.fake.now();
        desk.fake.world().by_itself(1, ms(after), Does::ComeForward);
        let out = open(&desk);
        assert!(!out.failed, "{}", out.text);
        desk.fake.pass((start + ms(5_000)).since(desk.fake.now()));
        assert_eq!(is_theirs(&desk), goes, "{after} ms: {:?}", desk.fake.person());
    }
}

#[test]
fn an_app_is_opened_when_the_persons_hands_have_been_still_for_a_second() {
    let desk = closed();
    let until = desk.fake.now() + ms(2_000);
    desk.fake.world().busy.push((Moment::default(), until));
    let out = open(&desk);
    assert!(!out.failed, "{}", out.text);
    let started = desk.fake.world().journal.is_empty() && desk.fake.now() >= until + ms(1_000);
    assert!(started && desk.fake.now() < until + ms(1_200), "{:?}", desk.fake.now());
    // They go on for ten seconds and longer: the next short pause has to do, and the answer says so.
    for (pause, opened) in [(400, true), (300, false)] {
        let desk = closed();
        let pauses = (0..100).map(|n| (Moment(ms(n * 1_000)), Moment(ms((n + 1) * 1_000 - pause))));
        desk.fake.world().busy.extend(pauses);
        let out = open(&desk);
        let when = desk.fake.now().0;
        assert_eq!(desk.fake.world().apps[0].app.running, opened, "{}", out.text);
        assert_eq!(out.text.starts_with("It was opened in a short pause, since"), opened, "{}", out.text);
        assert!(
            !opened || out.text.contains("Full name") && when > ms(10_000) && when < ms(11_500),
            "{when:?}"
        );
        assert!(opened || when >= ms(20_000), "{when:?}");
    }
    // They never pause: it isn't opened.
    let desk = closed();
    desk.fake.world().busy.push((Moment::default(), Moment(ms(600_000))));
    let out = open(&desk);
    assert_eq!(
        out.text,
        "Opening it can bring it in front, and the person is busy at the computer. Try again in a few seconds."
    );
    assert!(out.failed && !desk.fake.world().apps[0].app.running);
    assert_eq!(out.ruled.len(), 1, "only to be in it, and not to start it: {:?}", out.ruled);
}

#[test]
fn an_app_that_takes_its_time_to_start_is_waited_for() {
    for (hangs, there) in [(3_000, true), (9_000, true), (20_000, false)] {
        let desk = closed();
        let from = desk.fake.now();
        desk.fake.world().apps[0].hangs = from + ms(hangs);
        let out = open(&desk);
        let took = desk.fake.now().since(from);
        assert_eq!(!out.failed, there, "{hangs}: {}", out.text);
        assert_eq!(out.text == "It was opened. The app doesn't answer.", !there, "{}", out.text);
        // As soon as it answers, and not for ever.
        assert!(took < ms(hangs.min(10_000) + 1_700), "{hangs}: {took:?}");
        assert!(there || took >= ms(10_000), "{took:?}");
    }
    // It answers, and has nothing to show.
    let desk = closed();
    desk.fake.world().apps[0].widgets.clear();
    let out = open(&desk);
    assert_eq!(
        out.text,
        "It was opened, and is still starting: it has no window yet. Look again in a moment."
    );
    // The same, and then it hangs: that takes no longer.
    let desk = closed();
    let from = desk.fake.now();
    desk.fake.world().apps[0].widgets.clear();
    desk.fake.world().by_itself(1, ms(9_000), Does::Nap(60_000));
    let out = open(&desk);
    assert_eq!(out.text, "It was opened. The app doesn't answer.");
    assert!(desk.fake.now().since(from) < ms(11_700), "{:?}", desk.fake.now().since(from));
}

/// One that has shown its window and is then busy with itself has as long as one that shows none yet.
#[test]
fn an_app_just_opened_that_stops_answering_is_waited_for() {
    let mut slow = 0;
    for began in (0..400).step_by(5) {
        let desk = closed();
        desk.fake.world().by_itself(1, ms(began), Does::Nap(7_000));
        let out = open(&desk);
        assert!(!out.failed, "after {began} ms: {}", out.text);
        slow += u32::from(desk.fake.now().0 > ms(7_000));
    }
    assert!(slow > 0, "it never slept while it was looked at");
}

#[test]
fn nothing_comes_in_front_while_the_system_asks_something() {
    let desk = desk();
    // The system knows who was there before.
    assert!(is_theirs(&desk));
    (desk.fake.world().front, desk.fake.world().asks) = (None, true);
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(out.text.contains("It works only in front, and the system is asking the person something"));
    assert!(out.borrowed.is_empty() && desk.record().is_empty(), "{}", out.text);
    // They answer it, with a click.
    clicks(&desk);
    desk.fake.world().front = Some(ELSEWHERE);
    assert!(is_theirs(&desk));
    assert_eq!(confirmed(&desk.does(&[("press", "cmd+s", "")])), 1);
}

#[test]
fn when_a_borrowed_app_ends_the_person_gets_the_front_and_not_the_next_app() {
    let desk = desk();
    desk.fake.world().next = Some(2);
    // It ends as it comes forward.
    desk.fake.world().coming.push(Does::Quit);
    let out = desk.does(&[("front", "", "")]);
    assert!(out.failed && !out.text.contains("couldn't be given back"), "{}", out.text);
    desk.fake.pass(ms(100));
    assert!(is_theirs(&desk), "{:?}", desk.fake.person());
}

/// Nobody can promise that an app stays behind when it is started.
#[test]
fn starting_an_app_or_opening_a_file_follows_the_rule_for_coming_in_front() {
    let rule = |answer: &str| json!({"id": "mine", "what": "front", "answer": answer});
    let caller = |level: &str, answer: &str| {
        let every = json!({"id": "every", "app": "*", "answer": "allow"});
        let layer =
            json!({"who": "machine", "name": "tests", "level": level, "rules": [rule(answer), every]});
        Caller::read(&json!({"name": "tests", "layers": [layer]})).unwrap()
    };
    for (level, file) in [("full", None), ("ask", None), ("full", Some("/Users/me/plan.txt"))] {
        let look = |desk: &Desk| desk.engine.look(&desk.call(), Some("Form"), file, None);
        let mut desk = closed();
        desk.caller = caller(level, "never");
        let out = look(&desk);
        assert!(out.failed && !desk.fake.world().apps[0].app.running, "{}", out.text);
        assert!(out.text.contains("the answer to “front” is never"), "{}", out.text);
        // They are asked once, and told why.
        desk.caller = caller(level, "ask");
        let out = look(&desk);
        assert!(out.failed && !desk.fake.world().apps[0].app.running, "{}", out.text);
        desk.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
        let out = look(&desk);
        assert!(desk.fake.world().apps[0].app.running, "{}", out.text);
        let asked = desk.person.asked.lock().unwrap();
        assert_eq!(asked.len(), 2, "{asked:?}");
        assert!(asked.iter().all(|q| q.what.contains(". It can come in front of you")), "{asked:?}");
    }
    // One that runs is read without coming in front.
    let mut desk = desk();
    desk.caller = caller("full", "never");
    assert!(!open(&desk).failed);
}

/// The person is asked whether the app may be opened, and presses Stop instead. "Nobody answered" would have it tried again.
#[test]
fn a_stop_while_the_question_waits_is_what_the_agent_hears() {
    struct Stops<'a>(&'a Desk, AtomicUsize);
    impl Ask for Stops<'_> {
        fn ask(&self, _: &Question, halt: &dyn Fn() -> bool) -> Said {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.engine.stop(true);
            assert!(halt(), "whoever waits can see it");
            Said::Nothing
        }
    }
    let mut desk = closed();
    // Starting one follows the rule for the front.
    desk.caller = common::known(Caller::default());
    let asks = common::allows("asks", Some(What::Front), Where::AnyApp);
    desk.caller.layers[0].rules.push(Rule { answer: Answer::Ask, ..asks });
    let person = Stops(&desk, AtomicUsize::new(0));
    let out = desk.engine.look(&Call { person: &person, ..desk.call() }, Some("Form"), None, None);
    assert_eq!(person.1.load(Ordering::SeqCst), 1);
    assert!(out.failed && out.text.contains("Stopped by the person."), "{}", out.text);
    assert!(!desk.fake.world().apps[0].app.running);
}
