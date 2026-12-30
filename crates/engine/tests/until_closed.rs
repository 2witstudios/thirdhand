//! "Allow until it closes": a yes to a program whose connection is the job. 12 hours from the yes at most, by a clock
//! that the test sets.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::Desk;
use common::odd::Odd;
use engine::guard::{Ask, Question, Said};
use engine::rules::{AT_MOST, Answer, Caller, Rule, What, Where, Whose};
use engine::{Call, Engine, Limits, Outcome};
use hands::fake::{FakeApp, apps, w};
use hands::{Kind, Place, Role, Site};
use serde_json::json;

/// Somebody who always says this, and what they were asked.
struct Says(Said, Mutex<Vec<Question>>);

impl Ask for Says {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

fn says(said: Said) -> Says {
    Says(said, Mutex::default())
}

/// A program that isn't known, by its connection.
fn program(connection: u64) -> Caller {
    let agent = Some(Whose::Connection(connection));
    Caller { agent, job: Some(format!("connection {connection}")), until_closed: true, ..Caller::default() }
}

/// Clicks the form's button that nobody knows, and says how often the person was asked.
fn asked(desk: &Desk, caller: Caller) -> usize {
    let person = says(Said::Job);
    let steps = json!([{"do": "click", "target": "Import"}]);
    let out = desk.engine.act(&Call { caller, person: &person, cancelled: &|| false }, "Form", &steps);
    assert!(!out.failed, "{}", out.text);
    person.1.into_inner().unwrap().len()
}

/// The app and the button, each once; then half a day in which nothing is asked.
fn begun() -> Desk {
    let desk = Desk::new(vec![apps::form(1)]);
    // It is connected for longer than that before anybody says yes.
    desk.fake.pass(Duration::from_secs(AT_MOST + 60));
    assert_eq!([asked(&desk, program(1)), asked(&desk, program(1))], [2, 0]);
    desk
}

#[test]
fn it_holds_12_hours_from_the_yes() {
    let desk = begun();
    desk.fake.pass(Duration::from_secs(AT_MOST - 60));
    assert_eq!(asked(&desk, program(1)), 0);
    desk.fake.pass(Duration::from_secs(60));
    assert_eq!([asked(&desk, program(1)), asked(&desk, program(1))], [2, 0]);
    // An agent whose job somebody else ends isn't held to that.
    let known = || Caller { until_closed: false, ..program(2) };
    assert_eq!(asked(&desk, known()), 2);
    desk.fake.pass(Duration::from_secs(3 * AT_MOST));
    assert_eq!(asked(&desk, known()), 0);
}

#[test]
fn it_goes_on_while_the_computer_sleeps() {
    let desk = begun();
    desk.fake.world().slept += Duration::from_secs(AT_MOST - 60);
    assert_eq!(asked(&desk, program(1)), 0);
    desk.fake.world().slept += Duration::from_secs(60);
    assert_eq!(asked(&desk, program(1)), 2);
}

/// Then nobody can say how long ago the yes was. Clocks are put right by a little all the time, which is nothing.
#[test]
fn a_clock_that_was_set_ends_it() {
    let desk = begun();
    for (by, asks) in [(-60, 0), (60, 0), (61, 2), (-61, 2)] {
        desk.fake.world().date += by;
        assert_eq!([asked(&desk, program(1)), asked(&desk, program(1))], [asks, 0], "{by}");
    }
    // Also if nothing was done in between, so that the date is still a later one.
    desk.fake.pass(Duration::from_secs(8 * 60 * 60));
    desk.fake.world().date -= 6 * 60 * 60;
    assert_eq!(asked(&desk, program(1)), 2);
    // And it doesn't come back with the right time.
    desk.fake.world().date += 6 * 60 * 60;
    assert_eq!(asked(&desk, program(1)), 2);
}

/// A platform without a clock that goes on during sleep, or one whose date can't be right: such a yes isn't offered.
#[test]
fn without_a_clock_nothing_is_offered_that_ends() {
    // The second is what `date` says where the computer's clock is before 2026.
    for date in [None, Some(u64::MAX)] {
        let mut desk = Desk::new(vec![apps::form(1)]);
        let hands = Odd { uptime: date.is_some(), date, ..Odd::new(&desk.fake) };
        desk.engine = Engine::new(Arc::new(hands), Limits::default());
        for until_closed in [true, false] {
            let person = says(Said::Job);
            let steps = json!([{"do": "click", "target": "Import"}]);
            let caller = || Caller { until_closed, ..program(1) };
            for _ in 0..2 {
                let call = Call { caller: caller(), person: &person, cancelled: &|| false };
                assert!(!desk.engine.act(&call, "Form", &steps).failed);
            }
            let asked = person.1.into_inner().unwrap();
            assert!(asked.iter().all(|q| q.for_job.is_some() != until_closed));
            // One whose job somebody else ends has no need of a clock.
            assert_eq!(asked.len(), if until_closed { 4 } else { 2 });
        }
        // Whose each step is has no need of one either.
        let world = desk.fake.world();
        assert!(world.journal.windows(2).all(|two| two[0].agent == two[1].agent));
    }
}

#[test]
fn another_connection_begins_with_nothing() {
    let desk = begun();
    assert_eq!([asked(&desk, program(2)), asked(&desk, program(1))], [2, 0]);
    desk.engine.stop(true);
    desk.engine.stop(false);
    assert_eq!(asked(&desk, program(1)), 2);
}

/// The person says yes, and then stops everything while the call still runs.
#[test]
fn a_stop_ends_a_yes_of_a_call_that_still_runs() {
    let desk = Desk::new(vec![apps::form(1)]);
    let (person, looks) = (says(Said::Job), AtomicU64::new(0));
    let cancelled = || {
        if person.1.lock().unwrap().len() == 2 && looks.fetch_add(1, Ordering::SeqCst) == 1 {
            desk.engine.stop(true);
            desk.engine.stop(false);
        }
        false
    };
    let steps = json!([{"do": "click", "target": "Import"}]);
    desk.engine.act(&Call { caller: program(1), person: &person, cancelled: &cancelled }, "Form", &steps);
    assert!(looks.load(Ordering::SeqCst) > 1);
    assert_eq!(asked(&desk, program(1)), 2);
}

/// Also one that needs no yes for what is left, and though they let agents go on at once.
#[test]
fn a_stop_ends_the_call_itself() {
    let desk = Desk::new(vec![apps::form(1)]);
    let stopped = AtomicU64::new(0);
    let cancelled = || {
        let typed = desk.fake.world().apps[0].widgets.iter().any(|w| w.control.value == "Ana");
        if typed && stopped.fetch_add(1, Ordering::SeqCst) == 0 {
            desk.engine.stop(true);
            desk.engine.stop(false);
        }
        false
    };
    let fill = |target: &str, text: &str| json!({"do": "type", "target": target, "text": text});
    let steps = json!([fill("Full name", "Ana"), fill("Email", "ana@example.com")]);
    let out = desk.engine.act(&Call { cancelled: &cancelled, ..desk.call() }, "Form", &steps);
    assert!(out.failed && out.text.contains("Stopped by the person while this ran"), "{}", out.text);
    let filled =
        |desk: &Desk| desk.fake.world().apps[0].widgets.iter().any(|w| w.control.value.contains('@'));
    assert!(!filled(&desk));
    // The next call is another matter.
    assert!(!desk.act("Form", &steps).failed && filled(&desk));
}

/// The question says whether it can be had. Whoever shows it decides nothing.
#[test]
fn the_question_says_whether_it_is_offered() {
    let desk = Desk::new(vec![apps::form(1)]);
    let questions = |caller: Caller, risky: bool| {
        let person = says(Said::Once);
        let steps = json!([{"do": "click", "target": "Import", "risky": risky}]);
        desk.engine.act(&Call { caller, person: &person, cancelled: &|| false }, "Form", &steps);
        person.1.into_inner().unwrap()
    };
    let offered = |caller, risky| {
        questions(caller, risky).iter().map(|q| (q.for_job.is_some(), q.until_closed)).collect::<Vec<_>>()
    };
    assert_eq!(offered(program(1), false), [(true, true), (true, true)]);
    assert_eq!(offered(program(1), true), [(true, true), (false, true)]);
    assert_eq!(offered(Caller::default(), false), [(false, false), (false, false)]);
    let known = Caller { until_closed: false, ..program(3) };
    assert_eq!(offered(known.clone(), false), [(true, false), (true, false)]);
    let ends = |caller| questions(caller, false)[1].told(true, true);
    let also = "is one to this button also with other things filled in";
    assert!(ends(program(1)).ends_with(&format!(". A yes until it closes {also}")));
    assert!(ends(known).ends_with(&format!(". A yes for this job {also}")));
    assert!(!ends(Caller::default()).contains(also));
    // Where nobody can say it, nothing tells of it.
    for caller in [program(1), Caller { until_closed: false, ..program(3) }] {
        let question = &questions(caller, false)[1];
        for told in [question.what.clone(), question.told(false, true), question.told(false, false)] {
            assert!(!told.contains("A yes") && question.told(true, false).starts_with(&told), "{told}");
        }
    }
}

const PAGE: &str = "example.com/";

/// A browser that shows a page with and one without encryption, in a window each.
fn browser(address: &str) -> Desk {
    let mut app = FakeApp::new(1, "App", vec![w(Role::Window, "Shop"), w(Role::Page, "Shop").at(address)]);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = Caller::default();
    desk
}

fn look(desk: &Desk, caller: Caller, person: &Says) -> Outcome {
    let call = Call { caller, person, cancelled: &|| false };
    desk.engine.look(&call, Some("App"), None, None)
}

/// Goes to another address in the same window.
fn goes(desk: &Desk, address: &str) {
    desk.fake.world().apps[0].widgets[1].control.place = Place::page(address, None);
}

/// Without encryption it is another website, for a job and for good.
#[test]
fn a_page_without_encryption_is_another_website() {
    let (plain, safe) = (format!("http://{PAGE}"), format!("https://{PAGE}"));
    for (first, second) in [(&plain, &safe), (&safe, &plain)] {
        let desk = browser(first);
        let person = says(Said::Job);
        let count = || person.1.lock().unwrap().len();
        // The app and the page, and then nothing more there.
        assert!(!look(&desk, program(1), &person).failed);
        assert!(!look(&desk, program(1), &person).failed);
        assert_eq!(count(), 2, "{first}");
        goes(&desk, second);
        assert!(!look(&desk, program(1), &person).failed);
        assert_eq!(count(), 3, "{second} after {first}");
    }
    // A "never" for one says nothing of the other, and the question for one offers it alone.
    let desk = browser(&plain);
    let person = says(Said::Once);
    look(&desk, program(1), &person);
    let asked = person.1.lock().unwrap()[1].clone();
    let site = Where::Site(Site::Host("example.com:80".into()));
    let never = asked.never.unwrap();
    assert_eq!((asked.always, asked.for_job.is_some()), (None, true));
    assert_eq!(
        (never.answer, never.what, &never.place, &never.control),
        (Answer::Never, None, &Some(site), &None)
    );
    let mut caller = common::here();
    caller.layers[0].rules.push(never);
    let nobody = says(Said::Once);
    let out = look(&desk, caller.clone(), &nobody);
    assert!(out.text.contains("Not shown, and not allowed: example.com:80."), "{}", out.text);
    assert_eq!(nobody.1.lock().unwrap().len(), 0);
    goes(&desk, &safe);
    assert!(!look(&desk, caller, &nobody).failed);
    assert_eq!(nobody.1.lock().unwrap().len(), 1);
    // On this computer nobody is on the way.
    let always = |host: &str| {
        let desk = browser(&format!("http://{host}/"));
        let person = says(Said::Once);
        look(&desk, program(1), &person);
        let asked = person.1.lock().unwrap();
        asked[1].always.as_ref().map(|r| r.place == Some(Where::Site(Site::Host(host.into()))))
    };
    for own in ["localhost:3000", "app.localhost:3000", "127.0.0.1:8080", "127.8.9.1:3000", "[::1]:3000"] {
        assert_eq!(always(own), Some(true), "{own}");
    }
    // Somebody's domain, whatever it is called.
    for other in
        ["127.example.com:80", "127.0.0.1.example.com:80", "localhost.example.com:80", "128.0.0.1:80"]
    {
        assert_eq!(always(other), None, "{other}");
    }
    // A rule with a port holds without encryption too, so it is never for good, whichever port that is.
    for ported in ["example.com:8080", "example.com:443", "192.168.0.2:3000"] {
        assert_eq!(always(ported), None, "{ported}");
    }
}

/// Where "always" can't be had, "never" still can: by the button's name, whatever stands around it.
#[test]
fn never_is_offered_without_always() {
    let mut form = apps::form(1);
    form.widgets.push(w(Role::Checkbox, &"é".repeat(1_100)));
    let mut desk = Desk::new(vec![form]);
    desk.caller = common::here();
    let person = says(Said::Once);
    let steps = json!([{"do": "click", "target": "Import"}]);
    desk.engine.act(&Call { person: &person, ..desk.call() }, "Form", &steps);
    let question = person.1.lock().unwrap()[0].clone();
    assert_eq!(question.always, None);
    let never = question.never.unwrap();
    assert_eq!(
        (never.what, never.control.as_deref(), &never.exactly),
        (Some(What::Unclear), Some("Import…"), &None)
    );
    // It holds, also in another window of that app.
    let mut other = Desk::new(vec![apps::form(1)]);
    other.caller = Caller { layers: common::here().layers, ..Caller::default() };
    other.caller.layers[0].rules.push(Rule { id: "no".into(), ..never });
    let out = other.act("Form", &steps);
    assert!(out.failed && out.text.contains("REFUSED") && other.record().is_empty(), "{}", out.text);
}
