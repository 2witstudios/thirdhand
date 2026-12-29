//! The person is in another window of the very app that the agent works in. Then it is a window that is borrowed for, and
//! that has to be theirs again.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::{Desk, confirmed};
use engine::front::Back;
use engine::record::FrontRecord;
use hands::fake::{Does, apps};
use hands::{Hands, Moment, Window};

const KEPT: &str =
    "The front couldn't be given back: a window of the app may still be in front of the person's.";
const ENDS: &str = "This wasn't done, because a window of the app may still be in front of the person's.";
const UNSEEN: &str = "the system didn't say that it did";

/// "Newsletter" works only in the window that has the keyboard.
fn desk() -> Desk {
    let mut form = apps::form(1);
    form.widgets.iter_mut().find(|w| w.control.label == "Newsletter").unwrap().shy = true;
    let desk = Desk::new(vec![form, apps::settings(2)]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.fake.world().elsewhere_in = Some(1);
    they_go_to(&desk, 1);
    assert_eq!(desk.fake.person().front.theirs, Some(1));
    desk
}

fn they_go_to(desk: &Desk, run: u64) {
    let now = desk.fake.now();
    desk.fake.world().clicked = Some(now);
    desk.fake.world().by_itself(run, Duration::ZERO, Does::ComeForward);
    desk.fake.pass(Duration::from_millis(5));
}

fn window(desk: &Desk) -> Window {
    desk.fake.person().front.window
}

const TWICE: [(&str, &str, &str); 2] = [("click", "Newsletter", ""), ("type", "Full name", "Ada")];

#[test]
fn a_window_that_was_borrowed_for_is_given_back() {
    let desk = desk();
    let out = desk.does(&TWICE);
    assert_eq!(confirmed(&out), 2, "{}", out.text);
    assert!(!out.text.contains("given back") && !out.text.contains(UNSEEN), "{}", out.text);
    assert_eq!(out.borrowed.iter().map(|b| b.back).collect::<Vec<_>>(), [Back::Returned]);
    assert_eq!((window(&desk), desk.fake.world().borrowed.len()), (Window::Theirs, 1));
    assert!(desk.fake.world().borrowed[0].1 <= Duration::from_millis(250));
}

/// The system doesn't do it at the first asking, or at none.
#[test]
fn it_is_asked_once_more_and_then_said_and_nothing_more_is_done() {
    // Also where going back is a change of desktop, after which nobody can tell which window it is.
    for (clings, back, spaces) in
        [(1, Back::Returned, false), (2, Back::Kept, false), (1, Back::Returned, true), (2, Back::Kept, true)]
    {
        let desk = desk();
        (desk.fake.world().clings, desk.fake.world().spaces) = (clings, spaces);
        let out = desk.does(&TWICE);
        let kept = back == Back::Kept;
        assert_eq!(out.borrowed[0].back, back, "{}", out.text);
        assert_eq!((out.text.contains(KEPT), out.text.contains(ENDS)), (kept, kept), "{}", out.text);
        assert_eq!(confirmed(&out), if kept { 1 } else { 2 }, "{}", out.text);
        // Nor does anybody get the front as long as that is so.
        let next = desk.does(&[("front", "", "")]);
        let asked = desk.fake.world().asked.len();
        let says =
            "may still be in front of the person's: its app isn't answering, or the system doesn't say";
        assert_eq!(
            (asked, next.text.contains(says)),
            if kept { (1, true) } else { (2, false) },
            "{}",
            next.text
        );
    }
}

/// One that was asked for can come later.
#[test]
fn a_window_that_did_not_come_is_not_said_to_have_come_or_gone_back() {
    for steps in [&[("click", "Newsletter", "")][..], &[("front", "", "")][..]] {
        let desk = desk();
        // It stays as it was asked, since the system says nothing of it.
        (desk.fake.world().refuses, desk.fake.world().clings) = (true, 9);
        let out = desk.does(steps);
        assert_eq!(confirmed(&out), 0, "{}", out.text);
        assert!(out.text.contains(UNSEEN) && !out.text.contains(KEPT), "{}", out.text);
        assert!(out.borrowed.iter().all(|b| b.back == Back::NeverCame), "{:?}", out.borrowed);
    }
}

/// They click in another app while ours is in front of their window: from then on that is theirs, and nothing is lent.
#[test]
fn an_app_they_go_to_ends_it() {
    let desk = desk();
    desk.fake.world().clings = 2;
    let _ = desk.does(&TWICE[..1]);
    assert_eq!(window(&desk), Window::Ours);
    they_go_to(&desk, 2);
    let front = desk.fake.person().front;
    assert_eq!((front.theirs, front.window), (Some(2), Window::Theirs));
}

/// What was counted of their keys stays as it was once the app has ended, which it does long after the call here. While it
/// ran, the made-up app doesn't count one that went to our window of their own app. No platform tells that window yet.
#[test]
fn the_end_of_an_app_changes_nothing_about_a_key_before_it() {
    let desk = desk();
    (desk.fake.world().clings, desk.fake.world().key) = (2, Some((5, 0)));
    let _ = desk.does(&TWICE[..1]);
    assert_eq!((window(&desk), desk.fake.world().busy.len()), (Window::Ours, 1));
    let before = desk.fake.world().keyed.clone();
    desk.fake.world().by_itself(1, Duration::from_millis(400), Does::Quit);
    desk.fake.pass(Duration::from_secs(1));
    assert_ne!(desk.fake.person().front.app, Some(1));
    assert_eq!(desk.fake.world().keyed, before);
}

fn ms(ms: u64) -> Moment {
    Moment(Duration::from_millis(ms))
}

/// Nobody can tell which window it is after a change of desktop. What isn't known isn't back.
#[test]
fn a_window_that_was_lent_is_not_back_because_reports_were_missed() {
    for (lent, then) in
        [(Window::Theirs, Window::Theirs), (Window::Asked, Window::Asked), (Window::Ours, Window::Asked)]
    {
        let mut record = FrontRecord::default();
        let _ = record.came(1, ms(0), Duration::MAX);
        record.window(lent);
        record.missed(ms(10));
        assert_eq!(record.front().window, then);
        let _ = record.came(1, ms(20), Duration::ZERO);
        assert_eq!(record.front().window, then, "until the platform says it");
        record.window(Window::Theirs);
        assert_eq!(record.front().window, Window::Theirs);
    }
}

#[test]
fn what_is_said_of_the_window_while_the_system_asks_holds_after_it() {
    let mut record = FrontRecord::default();
    let _ = record.came(1, ms(0), Duration::MAX);
    record.window(Window::Ours);
    record.system(ms(10));
    record.window(Window::Theirs);
    let _ = record.came(1, ms(20), Duration::ZERO);
    assert_eq!(record.front().window, Window::Theirs);
}
