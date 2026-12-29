//! The front is borrowed only from someone, goes back whatever the app does, and an answer says so when it
//! didn't.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::{Desk, confirmed};
use engine::Limits;
use engine::front::Back;
use engine::rules::{Caller, Level};
use hands::fake::{Does, ELSEWHERE, FakeApp, apps, w};
use hands::{Hands, Role};

const KEPT: &str = "The front couldn't be given back";
const UNSEEN: &str = "the system didn't say that it did";

/// Saving it asks, since a plan is chosen in it, and the person says yes.
fn form() -> Desk {
    let desk = Desk::new(vec![apps::form(1), apps::settings(2)]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Whether the front is the person's, really and by the record.
fn is_theirs(desk: &Desk) -> bool {
    let front = desk.fake.person().front;
    (desk.fake.world().front, front.app, front.theirs) == (Some(ELSEWHERE), front.theirs, Some(ELSEWHERE))
}

#[test]
fn it_is_borrowed_when_the_persons_hands_have_been_still_for_a_second() {
    let desk = form();
    let now = desk.fake.now();
    // They type, pause for nine tenths of a second, and type on.
    let until = now + ms(2_500);
    desk.fake.world().busy.extend([(now, now + ms(1_100)), (now + ms(2_000), until)]);
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    let began = desk.fake.world().borrowed[0].0;
    assert!(began >= until + ms(1_000) && began < until + ms(1_200), "{began:?}");
}

#[test]
fn an_app_that_hangs_in_front_does_not_keep_it() {
    // At any moment of the borrowing, and before it.
    for (hangs, late) in (0..400).step_by(5).flat_map(|ms| [(ms, 0), (ms, 40)]) {
        let desk = form();
        desk.fake.world().late_reports = late;
        desk.fake.world().by_itself(1, ms(hangs), Does::Nap(5000));
        let out = desk.does(&[("press", "cmd+s", "")]);
        assert!(is_theirs(&desk), "hung after {hangs} ms: {}", out.text);
        assert!(
            !out.text.contains(KEPT) && out.borrowed.iter().all(|b| b.back == Back::Returned),
            "{}",
            out.text
        );
        for borrowed in &out.borrowed {
            assert_eq!(borrowed.from, Some(ELSEWHERE));
            assert!(borrowed.took <= Limits::default().borrow, "hung after {hangs} ms: {borrowed:?}");
        }
    }
}

#[test]
fn an_app_that_hangs_and_comes_forward_as_it_wakes_goes_back_while_the_person_types() {
    // Awake long after we gave up on it. The report is there at once, or late.
    for late in [0, 40] {
        let desk = form();
        desk.fake.world().late_reports = late;
        // It answers once more, and hangs as it is asked to come forward.
        let same = form();
        let _ = same.does(&[("front", "", "")]);
        let when = same.fake.world().borrowed[0].0.0;
        desk.fake.world().by_itself(1, when, Does::Nap(8000));
        let out = desk.does(&[("front", "", "")]);
        assert_eq!(confirmed(&out), 0, "{}", out.text);
        assert!(is_theirs(&desk) && desk.fake.world().borrowed.is_empty(), "{}", out.text);
        let now = desk.fake.now();
        desk.fake.world().busy.push((now, now + ms(20_000)));
        desk.fake.pass(ms(10_000));
        assert!(is_theirs(&desk));
        let borrowed = desk.fake.world().borrowed.clone();
        assert!(matches!(borrowed[..], [(_, took)] if took <= ms(late + 5)), "it came, once: {borrowed:?}");
    }
}

#[test]
fn an_app_that_comes_forward_by_itself_afterwards_goes_back_once() {
    let desk = form();
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    desk.fake.pass(Duration::from_secs(5));
    desk.fake.world().by_itself(1, ms(10), Does::ComeForward);
    desk.fake.pass(ms(100));
    assert!(is_theirs(&desk));
    // It means it.
    desk.fake.world().by_itself(1, ms(10), Does::ComeForward);
    desk.fake.pass(ms(100));
    assert_eq!(desk.fake.person().front.theirs, Some(1));
}

#[test]
fn another_app_that_comes_forward_meanwhile_stays_there() {
    let desk = form();
    // While the front is borrowed, which the same call on the same desktop does at the same time.
    let same = form();
    let _ = same.does(&[("press", "cmd+s", "")]);
    let when = same.fake.world().borrowed[0].0.0 + ms(20);
    desk.fake.world().by_itself(2, when, Does::ComeForward);
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert_eq!(desk.fake.person().front.theirs, Some(2), "{}", out.text);
    assert_eq!(desk.fake.world().front, Some(2));
}

/// They leave and come back while it is borrowed: then it is theirs, and nothing was to be given back.
#[test]
fn the_app_itself_stays_if_the_person_calls_it_meanwhile() {
    let desk = form();
    let same = form();
    let _ = same.does(&[("press", "cmd+s", "")]);
    let when = same.fake.world().borrowed[0].0.0;
    desk.fake.world().clicked = Some(hands::Moment(when + ms(25)));
    desk.fake.world().by_itself(2, when + ms(20), Does::ComeForward);
    desk.fake.world().by_itself(1, when + ms(30), Does::ComeForward);
    let out = desk.does(&[("press", "cmd+s", "")]);
    let front = desk.fake.person().front;
    assert_eq!((desk.fake.world().front, front.theirs), (Some(1), Some(1)), "{}", out.text);
    assert!(!out.text.contains(KEPT) && out.borrowed[0].back == Back::Returned, "{}", out.text);
}

/// The second time it is asked for, the system may take longer to say so. That isn't a front that was kept.
#[test]
fn a_front_that_goes_back_late_is_not_said_to_be_kept() {
    let desk = form();
    (desk.fake.world().late_reports, desk.fake.world().clings) = (150, 1);
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(!out.text.contains(KEPT) && out.borrowed[0].back == Back::Returned, "{:?}", out.borrowed);
    assert!(is_theirs(&desk));
}

#[test]
fn it_is_asked_for_twice_and_then_said() {
    for (clings, said) in [(0, false), (1, false), (2, true)] {
        let desk = form();
        desk.fake.world().clings = clings;
        let out = desk.does(&[("type", "Full name", "a"), ("press", "cmd+s", "")]);
        assert_eq!(out.text.contains(KEPT), said, "ignored {clings} times:\n{}", out.text);
        assert_eq!(
            out.borrowed.iter().map(|b| b.back).collect::<Vec<_>>(),
            [if said { Back::Kept } else { Back::Returned }]
        );
        assert_eq!(is_theirs(&desk), !said);
        // What was done in front was done.
        assert_eq!(confirmed(&out), 2, "{}", out.text);
        let line = out.text.lines().find(|l| l.contains(KEPT));
        assert!(line.is_none_or(|l| l.starts_with("2. ")), "it belongs to the step that borrowed it");
    }
}

/// An app comes forward up to half a second after it was clicked, and the system says so up to a quarter later. Found by
/// the random lists: seed 20815176764.
#[test]
fn an_app_that_comes_by_our_click_goes_back_however_late_that_is_told() {
    let mut went = 0;
    for (after, late) in (0..500).step_by(20).flat_map(|after| [0, 100, 225, 249].map(|late| (after, late))) {
        let rises = vec![Does::Later(after, Box::new(Does::ComeForward))];
        let widgets = vec![w(Role::Window, "Window"), w(Role::Button, "Rise").does(rises)];
        let mut desk = Desk::new(vec![FakeApp::new(1, "App", widgets)]);
        desk.caller = common::known(Caller::at(Level::Full));
        desk.fake.world().late_reports = late;
        let _ = desk.does(&[("click", "Rise", "")]);
        desk.fake.pass(ms(2_000));
        assert!(is_theirs(&desk), "{after} ms after it, told {late} ms late");
        went += usize::from(desk.fake.world().fronts.len() == 3);
    }
    assert_eq!(went, 25 * 4, "each came and went back");
}

/// It hangs as it is asked, comes by itself, hangs again, and only then does what it was asked. They click in their own app
/// in between. Found by the random lists: seed 7047877.
#[test]
fn an_app_that_comes_by_itself_can_still_do_what_it_was_asked() {
    for again in (0..3_000).step_by(100) {
        let desk = form();
        {
            let mut world = desk.fake.world();
            world.dozes = 1_830;
            world.by_itself(1, ms(700), Does::ComeForward);
            world.by_itself(1, ms(1_100), Does::Nap(again));
        }
        let _ = desk.does(&[("front", "", "")]);
        desk.fake.pass(ms(6_000));
        assert!(is_theirs(&desk) && !desk.fake.world().is_lent(), "{again}: {:?}", desk.fake.world().fronts);
    }
}

/// They may be looking at the app by now, or have called it. So nothing more is done there in this call, and the next one goes on.
#[test]
fn the_call_ends_when_the_front_was_not_given_back() {
    let desk = form();
    desk.fake.world().clings = 2;
    let more = [("click", "Newsletter", ""), ("press", "cmd+s", "")];
    let out = desk.does(&[&[("press", "cmd+s", "")], &more[..]].concat());
    let line = out.text.lines().find(|l| l.starts_with("2. ")).unwrap();
    assert!(
        line.contains("This wasn't done, because a window of the app may still be in front"),
        "{}",
        out.text
    );
    assert!(out.receipts.len() == 2 && out.failed && desk.fake.world().asked.len() == 1, "{}", out.text);
    assert_eq!(desk.fake.world().journal.len(), 1);
    assert_eq!(confirmed(&desk.does(&more[..1])), 1);
}

/// The front was the person's all along, so nothing may be said of giving it back.
#[test]
fn an_app_that_refuses_to_come_keeps_nothing() {
    for step in [("press", "cmd+s", ""), ("front", "", "")] {
        let desk = form();
        desk.fake.world().refuses = true;
        let out = desk.does(&[step]);
        assert!(!out.text.contains(KEPT) && out.text.contains(UNSEEN), "{}", out.text);
        assert!(out.borrowed.iter().all(|b| b.back == Back::NeverCame) && !out.borrowed.is_empty());
        assert!(is_theirs(&desk) && confirmed(&out) == 0, "{}", out.text);
    }
}

#[test]
fn a_system_that_reports_late_is_waited_for() {
    let desk = form();
    desk.fake.world().late_reports = 30;
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    assert!(out.borrowed[0].back == Back::Returned && out.borrowed[0].took >= ms(30), "{:?}", out.borrowed);
    assert!(is_theirs(&desk));
    // Later than there is time to wait for: what it says then is from before, and proves nothing.
    let desk = form();
    (desk.fake.world().late_reports, desk.fake.world().clings) = (234, 9);
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(out.text.contains(KEPT) && out.borrowed[0].back == Back::Kept, "{}", out.text);
    // Later than any wait: it isn't known whether it came, and it goes back when the report is there.
    let desk = form();
    desk.fake.world().late_reports = 900;
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(out.text.contains(UNSEEN) && out.borrowed[0].back == Back::NeverCame, "{}", out.text);
    desk.fake.pass(ms(3_000));
    assert!(is_theirs(&desk));
    // Later than there is time to wait for: what it says then is from before, and proves nothing.
    let desk = form();
    (desk.fake.world().late_reports, desk.fake.world().clings) = (234, 9);
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(out.text.contains(KEPT) && out.borrowed[0].back == Back::Kept, "{}", out.text);
    // Coming forward, too, is what the system says.
    let desk = form();
    desk.fake.world().late_reports = 30;
    let out = desk.does(&[("front", "", "")]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
}

#[test]
fn it_is_not_borrowed_from_nobody() {
    let desk = form();
    desk.fake.world().front = None;
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(out.text.contains("the system doesn't say which app is"), "{}", out.text);
    assert!(out.borrowed.is_empty() && desk.record().is_empty());
    // Known again, it goes on.
    desk.fake.world().front = Some(ELSEWHERE);
    assert_eq!(confirmed(&desk.does(&[("press", "cmd+s", "")])), 1);
}

#[test]
fn what_takes_long_to_judge_is_not_judged_in_front() {
    // The window is as it was judged: no more to think about.
    let desk = form();
    desk.fake.world().thinks = 60;
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    // It says something new whenever it is looked at. A yes would be for what it said before.
    let mut desk = form();
    desk.caller = engine::rules::Caller::at(engine::rules::Level::Full);
    desk.fake.world().thinks = 60;
    for at in 0..400 {
        desk.fake.world().by_itself(1, ms(at * 10), Does::Say(2, format!("New {at}")));
    }
    let before = desk.fake.world().journal.len();
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert!(out.failed && out.text.contains("too large to be judged"), "{}", out.text);
    let world = desk.fake.world();
    let done = world.journal[before..].iter().filter(|e| !matches!(e.action, hands::Action::Front)).count();
    assert_eq!(done, 0);
    drop(world);
    assert!(
        is_theirs(&desk) && !out.borrowed.is_empty() && out.borrowed.iter().all(|b| b.back == Back::Returned)
    );
}

/// It came, and then it hangs until the time in front is over. What is told is that, and what to do.
#[test]
fn an_app_that_is_too_slow_in_front_says_that_nothing_was_done() {
    for hangs in (0..60).step_by(5) {
        let desk = form();
        desk.fake.world().coming = vec![Does::Later(hangs, Box::new(Does::Nap(1_000)))];
        let out = desk.does(&[("press", "cmd+s", "")]);
        let nothing = !desk.fake.world().journal.iter().any(|e| !matches!(e.action, hands::Action::Front));
        let told = out.text.contains(
            "There wasn't enough time in front; nothing was done. Try once more. If that fails too, ",
        );
        assert_eq!(told, nothing, "{hangs}: {}", out.text);
        assert!(hangs > 30 || told, "{hangs}: {}", out.text);
        assert!(is_theirs(&desk) && !out.text.contains("doesn't answer"), "{hangs}: {}", out.text);
    }
}

/// A page can bring another of the same name just as its app comes forward. Which of them is meant isn't guessed.
#[test]
fn another_of_that_name_that_comes_in_front_is_told() {
    for (target, done) in [("Email", false), ("e2", true)] {
        let mut desk = form();
        desk.caller = common::known(engine::rules::Caller::at(engine::rules::Level::Full));
        {
            let mut world = desk.fake.world();
            let app = &mut world.apps[0];
            app.widgets[2].shy = true;
            let mut twin = app.widgets[2].clone().hidden();
            twin.control.id = app.id(11);
            app.widgets.push(twin);
            world.coming = vec![Does::Show(11, true)];
        }
        let out = desk.does(&[("type", target, "ana@example.com")]);
        assert_eq!(out.text.contains("2 controls have that label"), !done, "{}", out.text);
        let holds = desk.fake.world().apps[0].widgets[2].knows.value == "ana@example.com";
        assert!(holds == done && out.failed != done, "{}", out.text);
    }
}

/// The one it found goes just as the app comes forward, and one of the same name is there instead.
#[test]
fn another_of_that_name_is_not_taken_for_one_that_went() {
    let mut desk = form();
    desk.caller = common::known(engine::rules::Caller::at(engine::rules::Level::Full));
    {
        let mut world = desk.fake.world();
        let app = &mut world.apps[0];
        app.widgets[2].shy = true;
        let mut twin = app.widgets[2].clone().hidden();
        twin.control.id = app.id(11);
        app.widgets.push(twin);
        world.coming = vec![Does::Show(3, false), Does::Show(11, true)];
    }
    let out = desk.does(&[("type", "Email", "ana@example.com")]);
    assert!(out.failed && out.text.contains("It went away as it was being used."), "{}", out.text);
    let world = desk.fake.world();
    assert!(!world.journal.iter().any(|e| matches!(e.action, hands::Action::Write(..))), "{}", out.text);
}

/// A ref says which one is meant, and what has no name isn't meant by it: neither needs another try in front.
#[test]
fn a_twin_that_shows_only_in_front_matters_only_by_name() {
    for (target, label) in [("e2", "Email"), ("e2", ""), ("Email", "Email")] {
        let mut desk = form();
        desk.caller = common::known(engine::rules::Caller::at(engine::rules::Level::Full));
        {
            let mut world = desk.fake.world();
            let app = &mut world.apps[0];
            app.widgets[2].shy = true;
            app.widgets[2].control.label = label.into();
            let mut twin = app.widgets[2].clone().hidden();
            twin.control.id = app.id(11);
            app.widgets.push(twin);
            world.coming = vec![Does::Show(11, true), Does::Later(200, Box::new(Does::Show(11, false)))];
        }
        let out = desk.does(&[("type", target, "ana@example.com")]);
        let by_ref = target == "e2";
        assert_eq!(confirmed(&out), usize::from(by_ref), "{}", out.text);
        assert!(!by_ref || out.borrowed.len() == 1, "{}", out.text);
        assert_eq!(desk.fake.world().apps[0].widgets[2].knows.value.is_empty(), !by_ref, "{}", out.text);
    }
}
