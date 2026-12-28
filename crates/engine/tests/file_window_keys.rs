//! Every key and click that could open what is in a browser's window for files, where the platform says nothing of that
//! window: it is asked about as giving a file, also for whoever may do what is unclear.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, allows};
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Rule, What, Where};
use hands::fake::{Does, Fake, FakeApp, Opens, Twist, Widget, w};
use hands::{Action, Id, Kind, Moment, Place, Role};
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const FIELD: Option<Id> = Some(Id(1004));
const ROW: Option<Id> = Some(Id(1005));
const OPEN: Option<Id> = Some(Id(1006));
const UNSEEN: Option<Id> = Some(Id(9999));
/// The two ways to its button.
const CLICK: (&str, &str, &str) = ("click", "Open", "");
const CHOOSE: (&str, &str, &str) = ("choose", "Open", "C:\\made-up\\papers\\taxes.pdf");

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
    // It is waited for, not asked all the time.
    assert!(desk.fake.world().reads < 150, "{}", desk.fake.world().reads);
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
}

/// While the button is waited for, the person can go to its window and choose something else. That counts however short
/// it was, and the front that we lent doesn't, however late the system tells of it.
#[test]
fn it_is_pressed_from_behind_only_if_the_person_was_not_there_since() {
    let ms = Duration::from_millis;
    // `clicks`: whether the system tells that they did something that calls the app.
    let run = |visits: &[(u64, Moment)], clicks: bool, late: u64| {
        let desk = sees(800);
        // Whose the front is has been told by then.
        desk.does(&[("wait", "File name:", "")]);
        let mut world = desk.fake.world();
        world.apps.push(FakeApp::new(2, "Notes", vec![w(Role::Window, "Notes")]));
        world.late_reports = late;
        world.clicked = visits.first().filter(|_| clicks).map(|(_, at)| *at);
        let now = world.now;
        visits.iter().for_each(|(app, at)| world.by_itself(*app, at.since(now), Does::ComeForward));
        drop(world);
        let out = desk.does(&[("click", "Open", "")]);
        let world = desk.fake.world();
        let pressed = world.journal.iter().find(|e| matches!(e.action, Action::Press(_))).map(|e| e.at);
        (pressed, out.borrowed.len(), world.fronts.clone(), out.text)
    };
    // The report of our own is late, of its coming and of its going.
    for late in (0..500).step_by(10).chain([600, 800, 1_500, 100_000]) {
        let (pressed, borrowed, _, text) = run(&[], true, late);
        // Or the system says too late that it is back, and that is told.
        let unsure = late > 400 && text.contains("The front couldn't be given back");
        assert_eq!((pressed.is_some() != unsure, borrowed), (true, 1), "{late} ms late: {text}");
    }
    let (pressed, _, fronts, _) = run(&[], true, 0);
    let (back, pressed) = (fronts.last().unwrap().0, pressed.unwrap());
    assert!(pressed.since(back) > ms(500), "{fronts:?}, {pressed:?}");
    // They stay, or are away again within one moment, so that no look sees them. At any time since the front is back.
    let mut wrong = Vec::new();
    for after in (1..pressed.since(back).as_millis() as u64 - 5).step_by(7) {
        let at = back + ms(after);
        for (visits, clicks) in [(&[(1, at)][..], true), (&[(1, at), (2, at)], true), (&[(1, at)], false)] {
            // One that comes by itself while the front goes back is our doing, and nobody was there.
            if !clicks && after < 20 {
                continue;
            }
            let (pressed, borrowed, _, text) = run(visits, clicks, 0);
            let says = ["The person is in this app now", "isn't sent yet: press only that button again"];
            // Who stays there hears that they are to press it.
            let says = if clicks && visits.len() == 1 { &says[..1] } else { &says[..] };
            if pressed.is_some() || borrowed != 1 || !says.iter().any(|s| text.contains(s)) {
                wrong.push(format!("{after} ms after, {} visits, {clicks}: {text}", visits.len()));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong, the first: {}", wrong.len(), wrong[0]);
}

/// In front already, by the person, and in another of its windows: there is nothing to lend, and nobody is asked for nothing.
#[test]
fn where_the_person_is_in_the_app_they_are_to_press_it() {
    // They are there from the start, or come while the file is chosen.
    for (step, comes) in [(CLICK, None), (CHOOSE, None), (CHOOSE, Some(1)), (CHOOSE, Some(2))] {
        let desk = sees(20);
        match comes {
            Some(after) => desk.fake.world().by_itself(1, Duration::from_millis(after), Does::ComeForward),
            None => desk.fake.world().front = Some(1),
        }
        let out = desk.does(&[step]);
        assert_eq!((desk.record().len(), out.borrowed.len()), (0, 0), "{step:?}: {}", out.text);
        assert!(out.text.contains("Ask them to press it"), "{step:?} {comes:?}: {}", out.text);
        assert!(desk.person.asked.lock().unwrap().is_empty(), "{step:?} {comes:?}: {}", out.text);
    }
    // One that works from behind goes, wherever they are.
    for step in [CLICK, CHOOSE] {
        let desk = sees_after(None);
        desk.fake.world().front = Some(1);
        let out = desk.does(&[step]);
        assert_eq!((desk.record().len(), out.borrowed.len()), (1, 0), "{step:?}: {}", out.text);
    }
}

/// While its button is waited for in vain, the window says every time that it isn't what was judged. That ends too.
#[test]
fn a_window_that_never_rests_is_given_up_after_its_front() {
    let desk = sees(60_000);
    let path = "C:\\made-up\\papers\\taxes.pdf";
    desk.fake.world().twists.extend((3..20_000).map(|n| (n, Twist::Choose(path.into()))));
    let out = desk.does(&[CLICK]);
    let took = desk.fake.world().now;
    assert!(took < Moment(Duration::from_secs(3)), "{took:?}: {}", out.text);
    assert!(out.failed && desk.record().is_empty() && out.borrowed.len() == 1, "{}", out.text);
}

/// Nor is it told to press it for an agent that may not: that one hears what keeps it out.
#[test]
fn whoever_may_not_give_a_file_hears_that_and_not_where_the_person_is() {
    for (site, step) in [(false, CLICK), (true, CLICK), (false, CHOOSE), (true, CHOOSE)] {
        let mut desk = sees(20);
        desk.fake.world().front = Some(1);
        let what = if site { None } else { Some(What::Upload) };
        let no = Rule { answer: Answer::Never, ..allows("no", what, Where::AnySite) };
        desk.caller.layers[0].rules.push(no);
        if site {
            desk.caller.kept.retain(|rule| rule.id != "sites");
        }
        let out = desk.does(&[step]);
        assert!(out.failed && !out.text.contains("Ask them to press it"), "{site}: {}", out.text);
        assert!(desk.record().is_empty() && out.borrowed.is_empty(), "{site}: {}", out.text);
    }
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

/// What the platform says is only the person's to give: nobody is asked, no front is lent, and the agent hears why.
#[test]
fn what_is_withheld_is_neither_asked_about_nor_pressed() {
    let why = "Ask the person to give the folder.";
    for sees in [None, Some(20)] {
        for step in [("click", "Open", ""), ("open", "Open", "")] {
            let desk = sees_after(sees);
            desk.fake.world().apps[0].opens.as_mut().unwrap().withheld = vec![(6, why)];
            let out = desk.does(&[step]);
            assert!(
                out.failed && out.text.contains(why) && out.borrowed.is_empty(),
                "{step:?}: {}",
                out.text
            );
            assert!(desk.record().is_empty() && desk.person.asked.lock().unwrap().is_empty(), "{step:?}");
        }
    }
}

/// Says yes, and is in the app for a moment while the second question is there.
struct Visits(Arc<Fake>, Mutex<usize>, bool);

impl Ask for Visits {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        let mut asked = self.1.lock().unwrap();
        *asked += 1;
        if *asked == 2 && self.2 {
            let mut world = self.0.world();
            for (app, after) in [(1, 1), (2, 2)] {
                world.by_itself(app, Duration::from_millis(after), Does::ComeForward);
            }
        }
        // The button works by the time they answer.
        if *asked == 2 {
            self.0.pass(Duration::from_secs(1));
        }
        Said::Once
    }
}

/// The question can stand there for long, so what happened meanwhile is looked at once more after the answer.
#[test]
fn nor_if_the_person_was_there_while_they_were_asked() {
    for visits in [false, true] {
        let desk = sees(800);
        desk.does(&[("wait", "File name:", "")]);
        let other = "C:\\made-up\\papers\\notes.txt";
        let mut world = desk.fake.world();
        world.apps.push(FakeApp::new(2, "Notes", vec![w(Role::Window, "Notes")]));
        world.apps[0].opens.as_mut().unwrap().disk.push((other.into(), other.into()));
        world.by_itself(1, Duration::from_millis(500), Does::Say(4, other.into()));
        drop(world);
        let person = Visits(desk.fake.clone(), Mutex::default(), visits);
        let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
        let out = desk.engine.act(&call, "Browser", &json!([{ "do": "click", "target": "Open" }]));
        assert_eq!(*person.1.lock().unwrap(), 2, "{visits}: {}", out.text);
        assert_eq!(desk.record().is_empty(), visits, "{visits}: {}", out.text);
    }
}
