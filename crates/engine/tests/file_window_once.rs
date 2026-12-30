//! Whoever said yes to a file isn't asked for it a second time in the same words, however much changes while they think.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
mod shop;

use engine::guard::{Ask, Question, Said};
use engine::{COVERED, Call};
use hands::fake::{Fake, FakeApp, w};
use hands::{Id, Place, Role};
use serde_json::json;
use shop::{DIALOG, FIELD, NOTES, TAXES, WAY, asked, rows};
use std::sync::{Arc, Mutex};

/// Says yes, and something changes while they think about the first question.
struct Meanwhile(Arc<Fake>, Mutex<Vec<[String; 2]>>, fn(&mut FakeApp));

impl Ask for Meanwhile {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        let mut asked = self.1.lock().unwrap();
        if asked.is_empty() {
            self.2(&mut self.0.world().apps[0]);
        }
        asked.push([question.what.clone(), question.window.clone()]);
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
        assert!(all[0][0].contains(TAXES), "{all:?}");
        let windows = all.iter().map(|[_, window]| window.clone()).collect::<Vec<_>>();
        ((all.len(), all.last().unwrap()[0].contains(TAXES), desk.record().len(), out.failed), windows)
    };
    let gives = |change| of(true, change).0;
    let once = (1, true, 1, false);
    assert_eq!(gives(|_| ()), once);
    assert_eq!(gives(|app| app.widgets.push(w(Role::Button, "One more"))), once, "the page goes on loading");
    assert_eq!(gives(|app| app.widgets[0].control.label = "Shop, 3 new".into()), once, "and has a new title");
    assert_eq!(gives(|app| app.nth(WAY).unwrap().control.selected = true), once, "another row lights up");
    // Where nobody can tell which page asked, the question names the window for files, so another name there is another question.
    assert_eq!(of(false, |_| ()).0, once);
    assert_eq!(of(false, |app| app.widgets[0].control.label = "Shop, 3 new".into()).0, once, "no name of it");
    let ((times, same, ..), windows) =
        of(false, |app| app.nth(DIALOG).unwrap().control.label = "Open, 3 new".into());
    assert_eq!((times, same), (2, true), "it is called something else, and no page is told");
    assert_ne!(windows[0], windows[1], "each question names it as it is by then");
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

/// The page behind can be covered by then. A file still goes to a page that is known, and one that nobody can tell gets none.
#[test]
fn a_file_goes_to_a_covered_page_only_if_that_is_known() {
    for known in [true, false] {
        let desk = rows();
        assert!(!desk.does(&[("click", "taxes 2026.pdf", "")]).failed);
        {
            let mut world = desk.fake.world();
            let app = &mut world.apps[0];
            app.widgets.iter_mut().filter(|w| w.control.in_page()).for_each(|w| w.hidden = true);
            app.pageless = vec![(app.widgets[0].control.id, Some(COVERED))];
            if !known {
                app.opens.as_mut().unwrap().page = None;
            }
        }
        let out = desk.does(&[("click", "Open", "")]);
        let (asked, gave) = (asked(&desk).len(), desk.record().len());
        assert_eq!(
            (asked, gave, out.failed),
            if known { (1, 1, false) } else { (0, 0, true) },
            "{}",
            out.text
        );
        let says = [COVERED, "Nothing was done", "the person can move what lies over it"];
        assert!(known || says.iter().all(|words| out.text.contains(words)), "{}", out.text);
    }
}
