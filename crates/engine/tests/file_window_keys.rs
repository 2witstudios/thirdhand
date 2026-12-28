//! Every key and click that could open what is in a browser's window for files, where the platform says nothing of that
//! window: it is asked about as giving a file, also for whoever may do what is unclear.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, allows};
use engine::rules::{Rule, What, Where};
use hands::fake::{Does, FakeApp, Opens, Twist, Widget, w};
use hands::{Action, Id, Kind, Moment, Place, Role};
use std::time::Duration;

const FIELD: Option<Id> = Some(Id(1004));
const ROW: Option<Id> = Some(Id(1005));
const OPEN: Option<Id> = Some(Id(1006));
const UNSEEN: Option<Id> = Some(Id(9999));

fn desk(focus: Option<Id>, default: Option<Id>) -> Desk {
    let deep = |mut widget: Widget, depth| {
        widget.control.depth = depth;
        widget
    };
    let opened = || vec![Does::Record("opened".into())];
    let mut page = deep(w(Role::Page, "Shop"), 1);
    page.control.place = Place::page("https://example.com/", None);
    let all = vec![
        deep(w(Role::Window, "Shop"), 0),
        page,
        deep(w(Role::Dialog, "Open"), 1),
        deep(w(Role::Combo, "File name:"), 2).holds("C:\\made-up\\papers\\taxes.pdf"),
        deep(w(Role::Row, "notes.txt"), 3).does(opened()),
        deep(w(Role::Button, "Open"), 2).does(opened()),
        deep(w(Role::Button, "Cancel"), 2),
    ];
    let mut app = FakeApp::new(1, "Browser", all);
    app.app.kind = Kind::Browser;
    (app.focus, app.default) = (focus, default);
    let mut desk = Desk::new(vec![app]);
    desk.caller.kept.push(allows("sites", None, Where::AnySite));
    desk.caller.layers[0]
        .rules
        .push(Rule { place: None, ..allows("unclear", Some(What::Unclear), Where::AnyApp) });
    desk
}

#[test]
fn no_key_and_no_click_opens_it_unasked() {
    let mut wrong = Vec::new();
    for focus in [None, FIELD, ROW, OPEN, UNSEEN] {
        for default in [None, OPEN, UNSEEN] {
            for (verb, target) in [
                ("press", "return"),
                ("press", "space"),
                ("press", "alt+o"),
                ("press", "ctrl+o"),
                ("press", "cmd+o"),
                ("press", "ctrl+return"),
                ("open", "notes.txt"),
                ("click", "Open"),
            ] {
                let desk = desk(focus, default);
                let out = desk.does(&[(verb, target, "")]);
                let asked = desk.person.asked.lock().unwrap();
                let told = asked.iter().any(|q| q.risk.to_string() == "hands a file to a website");
                // A space goes into the field, and what is refused opens nothing.
                let writes = target == "space" && focus == FIELD;
                if !(told || writes || out.failed && asked.is_empty()) || !desk.record().is_empty() {
                    wrong.push(format!("{verb} {target}, cursor {focus:?}, default {default:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} unasked:\n{}", wrong.len(), wrong.join("\n"));
}

/// A button can work only once its app was in front with the file chosen, and a moment later. `sees` is when, counted
/// from when the app was asked to come.
fn sees(after: u64) -> Desk {
    sees_after(Some(after))
}

fn sees_after(sees: Option<u64>) -> Desk {
    let desk = desk(FIELD, OPEN);
    let path = "C:\\made-up\\papers\\taxes.pdf".to_owned();
    let page = Some(Place::page("https://example.com/", None));
    let opens = Opens { by: (4, 6), disk: vec![(path.clone(), path)], page, sees, ..Opens::default() };
    desk.fake.world().apps[0].opens = Some(opens);
    desk.person.yes.store(true, std::sync::atomic::Ordering::Relaxed);
    desk
}

#[test]
fn a_button_that_has_to_see_the_file_in_front_gets_the_front_once() {
    // Before the front is back, a moment after, and as late as it is waited for.
    for after in [20, 400, 900] {
        let desk = sees(after);
        let out = desk.does(&[("click", "Open", "")]);
        assert_eq!(desk.record(), ["opened"], "{after} ms: {}", out.text);
        assert_eq!((desk.person.asked.lock().unwrap().len(), out.borrowed.len()), (1, 1), "{after} ms");
    }
    let desk = sees(60_000);
    let out = desk.does(&[("click", "Open", "")]);
    assert!(out.text.contains("It stayed disabled, even with the app in front."), "{}", out.text);
    assert_eq!((desk.record().len(), out.borrowed.len()), (0, 1), "{}", out.text);
}

/// A press that was sent and never answered may have given the file.
#[test]
fn what_was_sent_in_front_without_an_answer_is_not_sent_again() {
    for happens in [true, false] {
        // Awake as soon as it is in front.
        let desk = sees(20);
        desk.fake.world().twists.extend((1..50).map(|n| (n, Twist::Hang { happens })));
        let out = desk.does(&[("click", "Open", "")]);
        let sent = desk.fake.world().journal.iter().filter(|e| matches!(e.action, Action::Press(_))).count();
        assert_eq!(
            (sent, desk.record().len(), out.borrowed.len()),
            (1, usize::from(happens), 1),
            "{}",
            out.text
        );
        assert!(out.text.contains("NOT CONFIRMED"), "{}", out.text);
    }
}

#[test]
fn before_it_is_pressed_from_behind_all_is_looked_at_again() {
    let ms = Duration::from_millis;
    // The person chooses another file meanwhile: asked about once more, with that one.
    let desk = sees(800);
    let other = "C:\\made-up\\papers\\notes.txt";
    desk.fake.world().apps[0].opens.as_mut().unwrap().disk.push((other.into(), other.into()));
    desk.fake.world().by_itself(1, ms(500), Does::Say(4, other.into()));
    let out = desk.does(&[("click", "Open", "")]);
    let asked = desk.person.asked.lock().unwrap().clone();
    assert_eq!((asked.len(), out.borrowed.len()), (2, 1), "{}", out.text);
    assert!(asked[0].what.contains("taxes.pdf") && asked[1].what.contains("notes.txt"), "{asked:?}");
    // The page behind it leads elsewhere: the window stays the first website's.
    let desk = sees(800);
    desk.fake.world().by_itself(1, ms(500), Does::Lead(2, "https://shop.example.org/".into()));
    desk.does(&[("click", "Open", "")]);
    let asked = desk.person.asked.lock().unwrap().clone();
    assert!(asked.iter().all(|q| q.what.contains("on example.com")), "{asked:?}");
    // They click into it.
    let desk = sees(800);
    desk.fake.world().clicked = Some(Moment(ms(500)));
    desk.fake.world().by_itself(1, ms(510), Does::ComeForward);
    let out = desk.does(&[("click", "Open", "")]);
    assert_eq!(desk.record(), [""; 0], "{}", out.text);
    assert!(out.text.contains("Its app is in front now"), "{}", out.text);
}

/// Only a button that is disabled is waited for after that. Another goes the way of all.
#[test]
fn a_button_that_is_not_asleep_is_not_waited_for() {
    for (sees, waits) in [(None, false), (Some(60_000), true)] {
        let desk = sees_after(sees);
        desk.fake.world().apps[0].nth(6).unwrap().shy = true;
        // The app never comes, so it isn't pressed in front either.
        desk.fake.world().refuses = true;
        let out = desk.does(&[("click", "Open", "")]);
        let took = desk.fake.world().now;
        assert_eq!((desk.record().len(), out.borrowed.len()), (0, 1), "{}", out.text);
        assert_eq!(took > Moment(Duration::from_secs(1)), waits, "{sees:?}: {took:?}: {}", out.text);
    }
}
