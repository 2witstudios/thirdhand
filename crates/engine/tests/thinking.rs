//! What may happen while the person thinks, which can take minutes.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;
use std::time::Duration;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Question, Said};
use hands::fake::{Does, Fake, FakeApp, apps, w};
use hands::{Action, Id, Kind, Role};
use serde_json::{Value, json};

/// Does something to the desktop before they answer.
struct Slow<'a, F: Fn(&Fake) + Sync>(&'a Fake, F, Said);

impl<F: Fn(&Fake) + Sync> Ask for Slow<'_, F> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        (self.1)(self.0);
        if self.2 == Said::Once { common::only_this(question) } else { self.2 }
    }
}

fn act(desk: &Desk, steps: &Value, said: Said, meanwhile: impl Fn(&Fake) + Sync) -> (bool, String) {
    let person = Slow(&desk.fake, meanwhile, said);
    let name = desk.fake.world().apps[0].app.name.clone();
    let out = desk.engine.act(
        &Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false },
        &name,
        steps,
    );
    (!out.failed, out.text)
}

/// Whether any list of options is showing.
fn open(fake: &Fake) -> bool {
    fake.world().apps[0].widgets.iter().any(|w| w.open)
}

#[test]
fn no_list_is_left_open_while_the_person_thinks() {
    let desk = Desk::new(vec![apps::form(1)]);
    let steps = json!([{"do": "choose", "target": "Plan", "text": "Delete account"}]);
    for said in [Said::No, Said::Once] {
        let (ok, text) = act(&desk, &steps, said, |fake| assert!(!open(fake), "it has their keys"));
        assert_eq!(ok, said == Said::Once, "{text}");
        assert!(!open(&desk.fake));
    }
    let world = desk.fake.world();
    assert!(world.apps[0].widgets.iter().any(|w| w.knows.value == "Delete account"));
}

#[test]
fn a_yes_to_keys_is_for_what_was_selected() {
    let files = || {
        let rows = ["Old notes", "Tax return"].map(|n| w(Role::Row, n));
        let mut app = FakeApp::new(1, "Files", rows.to_vec());
        app.app.kind = Kind::Files;
        app.widgets[0].control.selected = true;
        app.focus = Some(app.widgets[0].control.id);
        app
    };
    let steps = json!([{"do": "press", "target": "delete"}]);
    // Asked about the other one, they say no.
    let said = "asked: Something changed since your yes, so once more: ";
    let select = |fake: &Fake| {
        let mut world = fake.world();
        for (i, w) in world.apps[0].widgets.iter_mut().enumerate() {
            w.control.selected = i == 1;
        }
    };
    let (_, text) = act(&Desk::new(vec![files()]), &steps, Said::Once, select);
    assert!(text.contains(said), "{text}");
    let (_, text) = act(&Desk::new(vec![files()]), &steps, Said::Once, |_| ());
    assert!(!text.contains(said) && !text.contains("REFUSED"), "{text}");
}

#[test]
fn a_yes_is_for_the_whole_name_however_long() {
    let long = |end: &str| format!("Send to {}{end}", "ana, ".repeat(100));
    let app =
        FakeApp::new(1, "Post", vec![w(Role::Button, &long("ben")).does(vec![Does::Record("sent".into())])]);
    let desk = Desk::new(vec![app]);
    let look = desk.look("Post");
    let button = look.split(['[', ']']).nth(1).unwrap().to_owned();
    let steps = json!([{"do": "click", "target": button}]);
    let (ok, text) = act(&desk, &steps, Said::Once, |fake| {
        fake.world().apps[0].widgets[0].control.label = long("everyone");
    });
    assert!(!ok && text.contains(common::ONCE_MORE), "{text}");
    assert!(desk.record().is_empty());
    assert!(act(&desk, &steps, Said::Once, |_| ()).0);
    assert_eq!(desk.record(), ["sent"]);
}

#[test]
fn the_agent_hears_why_it_was_no_yes() {
    let desk = Desk::new(vec![apps::form(1)]);
    let steps = json!([{"do": "click", "target": "Import", "risky": true}]);
    for (said, words) in [
        (Said::No, "The person was asked and didn't allow it. "),
        (
            Said::Nothing,
            "The person was asked and didn't answer in time. Without their yes this isn't done. ",
        ),
        (Said::Nobody, "The person couldn't be asked. Without their yes this isn't done. "),
        (Said::Unanswered("They were busy"), "They were busy. Without their yes this isn't done. "),
    ] {
        let (ok, text) = act(&desk, &steps, said, |_| ());
        assert!(!ok && text.contains(&format!("{words}Don't look for another way.")), "{text}");
    }
    assert!(desk.record().is_empty());
}

#[test]
fn a_yes_to_opening_a_file_is_for_that_app() {
    for (becomes, opens) in [("test.other", false), ("", true)] {
        let mut app = apps::form(1);
        app.app.kind = Kind::Files;
        let name = app.app.name.clone();
        let desk = Desk::new(vec![app]);
        let person = Slow(
            &desk.fake,
            |fake: &Fake| {
                if !becomes.is_empty() {
                    fake.world().apps[0].app.key = becomes.to_owned();
                }
            },
            Said::Once,
        );
        let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
        let out = desk.engine.look(&call, Some(&name), Some("/tmp/a.txt"), None);
        assert_eq!(!out.failed, opens, "{}", out.text);
        assert_eq!(out.text.contains("so their yes was for something else"), !opens, "{}", out.text);
    }
}

/// Says yes once, and no to whatever else is asked. After the yes their hands stay on the keyboard for
/// two seconds, so the front has to be waited for.
struct Typing<'a>(&'a Fake, Mutex<usize>, Option<Does>);

impl Ask for Typing<'_> {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        let mut asked = self.1.lock().unwrap();
        *asked += 1;
        if *asked > 1 {
            return Said::No;
        }
        let mut world = self.0.world();
        let now = world.now;
        world.busy.push((now, now + Duration::from_secs(2)));
        if let Some(does) = &self.2 {
            world.by_itself(1, Duration::from_secs(1), does.clone());
        }
        Said::Once
    }
}

#[test]
fn a_yes_outlasts_the_wait_for_the_front_only_for_the_same_thing() {
    let click = json!([{"do": "front"}, {"do": "click", "target": "e2", "risky": true}]);
    let press = json!([{"do": "front"}, {"do": "press", "target": "delete"}]);
    for (steps, renames) in [(click, 2), (press, 1)] {
        for changes in [false, true] {
            let mut app = FakeApp::new(
                1,
                "Form",
                vec![
                    w(Role::Row, "Old notes"),
                    w(Role::Button, "Tidy").does(vec![Does::Record("tidied".into())]),
                ],
            );
            app.widgets[0].control.selected = true;
            app.focus = Some(app.widgets[0].control.id);
            let desk = Desk::new(vec![app]);
            desk.look("Form");
            let does = changes.then(|| Does::Rename(renames, "Tax return".into()));
            let person = Typing(&desk.fake, Mutex::new(0), does);
            let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
            let out = desk.engine.act(&call, "Form", &steps);
            // Asked again about what it is now, and never done on the old yes.
            assert_eq!(*person.1.lock().unwrap(), 1 + usize::from(changes), "{}", out.text);
            let done = |a: &Action| matches!(a, Action::Press(_) | Action::Keys(..));
            let done = desk.fake.world().journal.iter().filter(|e| done(&e.action)).count();
            assert_eq!(done, usize::from(!changes), "{}", out.text);
        }
    }
}

/// A button is drawn anew and keeps its ref, and is called something else while they think of a later step. It is pressed
/// only by a yes to the new name.
#[test]
fn a_button_drawn_anew_is_asked_about_by_its_new_name() {
    let button = w(Role::Button, "Zorble").does(vec![Does::Record("used".into())]);
    let desk = Desk::new(vec![FakeApp::new(1, "Settings", vec![w(Role::Window, "Settings"), button])]);
    let line = desk.look("Settings").lines().find(|l| l.contains("Zorble")).unwrap().to_owned();
    let click = json!([{"do": "click", "target": line.split(['[', ']']).nth(1).unwrap()}]);
    let anew = |fake: &Fake| fake.world().apps[0].widgets[1].control.id = Id(5_000);
    assert!(act(&desk, &click, Said::Job, anew).0);
    assert!(desk.look("Settings").contains(&line), "it has another ref");
    let renamed = |fake: &Fake| fake.world().apps[0].widgets[1].control.label = "Delete account".into();
    let (ok, text) = act(&desk, &click, Said::Once, renamed);
    let again = format!("asked: {}click “Delete account”", common::ONCE_MORE);
    assert!(!ok && text.contains(&again), "{text}");
    assert_eq!(desk.record().len(), 1, "{text}");
}
