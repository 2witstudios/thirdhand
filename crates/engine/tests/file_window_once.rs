//! Whoever said yes to a file isn't asked for it a second time in the same words, however much changes while they think.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
mod shop;

use engine::Call;
use engine::guard::{Ask, Question, Said};
use hands::fake::{Fake, FakeApp, w};
use hands::{Id, Place, Role};
use serde_json::json;
use shop::{FIELD, NOTES, TAXES, WAY, rows};
use std::sync::{Arc, Mutex};

/// Says yes, and something changes while they think about the first question.
struct Meanwhile(Arc<Fake>, Mutex<Vec<String>>, fn(&mut FakeApp));

impl Ask for Meanwhile {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        let mut asked = self.1.lock().unwrap();
        if asked.is_empty() {
            self.2(&mut self.0.world().apps[0]);
        }
        asked.push(question.what.clone());
        Said::Once
    }
}

/// What the question names is a file and a website. The page behind goes on loading while they read it, and so may the list.
#[test]
fn a_yes_to_a_file_holds_whatever_else_changes_meanwhile() {
    let of = |known: bool, change| {
        let desk = rows();
        assert!(!desk.does(&[("click", "taxes 2026.pdf", "")]).failed);
        if !known {
            desk.fake.world().apps[0].opens.as_mut().unwrap().page = None;
        }
        let person = Meanwhile(desk.fake.clone(), Mutex::default(), change);
        let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
        let out = desk.engine.act(&call, "Browser", &json!([{ "do": "click", "target": "Open" }]));
        let all = person.1.into_inner().unwrap();
        assert!(all[0].contains(TAXES), "{all:?}");
        (all.len(), all.last().unwrap().contains(TAXES), desk.record().len(), out.failed)
    };
    let gives = |change| of(true, change);
    let once = (1, true, 1, false);
    assert_eq!(gives(|_| ()), once);
    assert_eq!(gives(|app| app.widgets.push(w(Role::Button, "One more"))), once, "the page goes on loading");
    assert_eq!(gives(|app| app.widgets[0].control.label = "Shop, 3 new".into()), once, "and has a new title");
    assert_eq!(gives(|app| app.nth(WAY).unwrap().control.selected = true), once, "another row lights up");
    // Where nobody can tell which page asked, the name of the window is all the person has to go by.
    assert_eq!(of(false, |_| ()), once);
    let (times, same, ..) = of(false, |app| app.widgets[0].control.label = "Shop, 3 new".into());
    assert_eq!((times, same), (2, true), "a new title, and no page is told");
    // Another file is another question, and so is another button.
    let other = |app: &mut FakeApp| app.nth(FIELD).unwrap().control.value = NOTES.into();
    let (times, same, ..) = gives(other);
    assert_eq!((times, same), (2, false), "another file");
    let button = |app: &mut FakeApp| {
        let old =
            app.widgets.iter().position(|w| w.control.label == "Open" && w.control.role == Role::Button);
        app.widgets[old.unwrap()].control.id = Id(1_900);
        app.opens.as_mut().unwrap().by.1 = 900;
    };
    assert_eq!(gives(button).0, 2, "another button");
    // And for another website it isn't done at all.
    let page = |app: &mut FakeApp| {
        app.opens.as_mut().unwrap().page = Some(Place::page("https://shop.example.net/", None));
    };
    let (_, _, given, failed) = gives(page);
    assert!(given == 0 && failed, "another website");
}
