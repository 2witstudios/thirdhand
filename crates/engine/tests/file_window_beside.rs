//! A window for files while another window of the browser lies wholly under others, so that its page isn't told. The window for files has
//! no page of its own, and whose page counts for it is the one that asked.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
mod shop;

use common::{Desk, SITE};
use engine::guard::{Ask, Question, Said};
use engine::{COVERED, Call};
use hands::fake::{Fake, FakeApp, w};
use hands::{Id, Place, Role};
use serde_json::json;
use shop::{FIELD, ROW, TAXES, THEIRS, asked, rows};
use std::sync::{Arc, Mutex};

const LOOKS: &str = "look through your files to find one for the page on example.com";
const BANK: Id = Id(2_000);

type Change = fn(&mut FakeApp);

/// Another window, wholly covered.
fn another(app: &mut FakeApp) {
    let mut bank = w(Role::Window, "Bank");
    bank.control.id = BANK;
    app.widgets.push(bank);
    app.pageless = vec![(BANK, Some(COVERED))];
}

/// The page that asked is the covered one, and the other window's is in sight.
fn covers_it(app: &mut FakeApp) {
    let mut page = w(Role::Page, "Bank").at("https://bank.example.org/");
    (page.control.id, page.control.depth) = (Id(2_001), 1);
    app.widgets.push(page);
    app.widgets
        .iter_mut()
        .filter(|w| w.control.id.0 < 2_000 && w.control.in_page())
        .for_each(|w| w.hidden = true);
    app.pageless = vec![(app.widgets[0].control.id, Some(COVERED))];
}

fn desk(more: &[Change]) -> Desk {
    let desk = rows();
    more.iter().for_each(|change| change(&mut desk.fake.world().apps[0]));
    desk
}

fn chosen(desk: &Desk) -> String {
    desk.fake.world().apps[0].nth(FIELD).unwrap().control.value.clone()
}

/// Two windows exactly over each other, and the one on top asks: it goes as if there were no other.
#[test]
fn a_file_is_chosen_beside_a_covered_window_for_the_page_that_asked() {
    let desk = desk(&[another]);
    let out = desk.does(&[("click", "taxes 2026.pdf", "")]);
    assert!(!out.failed && asked(&desk).is_empty(), "{:?} {}", asked(&desk), out.text);
    assert_eq!(chosen(&desk), TAXES);
    let out = desk.does(&[("click", "Downloads", "")]);
    assert!(!out.failed, "{}", out.text);
    assert_eq!((asked(&desk), desk.record()), (vec![LOOKS.to_owned()], vec!["shows Downloads".to_owned()]));
    // What gives it asks for itself.
    assert!(!desk.does(&[("click", "Open", "")]).failed);
    let all = asked(&desk);
    assert!(all.len() == 2 && all[1].contains(&format!("the file “{TAXES}” on {SITE}")), "{all:?}");
    assert_eq!(desk.record().last().unwrap(), &format!("opened {TAXES}"));
}

/// Which of two windows with the same website asked can't be told, and the known limits say so: with one in sight a file is chosen though
/// the covered one asked. Giving it is asked about as ever, with the whole path and the website.
#[test]
fn a_file_is_chosen_for_the_covered_one_of_two_pages_of_a_website() {
    let same = |app: &mut FakeApp| {
        app.widgets.last_mut().unwrap().control.place = Place::page(&format!("https://{SITE}/other"), None);
    };
    let desk = desk(&[another, covers_it, same]);
    let out = desk.does(&[("click", "taxes 2026.pdf", "")]);
    assert!(!out.failed && asked(&desk).is_empty(), "{:?} {}", asked(&desk), out.text);
    assert_eq!(chosen(&desk), TAXES);
    let out = desk.does(&[("click", "Open", "")]);
    let all = asked(&desk);
    assert!(!out.failed && all.len() == 1, "{all:?} {}", out.text);
    assert!(all[0].contains(&format!("the file “{TAXES}” on {SITE}")), "{all:?}");
    assert_eq!(desk.record(), [format!("opened {TAXES}")]);
}

/// Nothing is chosen for a page that may be old, nor for one that nobody can tell.
#[test]
fn no_file_is_chosen_for_a_page_that_is_covered_or_not_known() {
    let unknown = |app: &mut FakeApp| app.opens.as_mut().unwrap().page = None;
    let cases: [(&str, &[Change]); 2] =
        [("it is the covered one", &[another, covers_it]), ("it isn't known", &[another, unknown])];
    for (name, more) in cases {
        for row in ["taxes 2026.pdf", "Downloads"] {
            let desk = desk(more);
            let out = desk.does(&[("click", row, "")]);
            assert!(out.failed && out.text.contains(COVERED), "{name}, {row}: {}", out.text);
            assert!(asked(&desk).is_empty() && desk.record().is_empty(), "{name}, {row}");
            assert_eq!(chosen(&desk), THEIRS, "{name}, {row}");
        }
    }
}

/// Says yes, and by then the page that asked is covered.
struct Covers(Arc<Fake>, Mutex<usize>);

impl Ask for Covers {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        *self.1.lock().unwrap() += 1;
        covers_it(&mut self.0.world().apps[0]);
        Said::Once
    }
}

#[test]
fn a_yes_shows_no_folder_once_the_page_that_asked_is_covered() {
    let desk = desk(&[another]);
    let person = Covers(desk.fake.clone(), Mutex::default());
    let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
    let out = desk.engine.act(&call, "Browser", &json!([{ "do": "click", "target": "Downloads" }]));
    assert_eq!(person.1.into_inner().unwrap(), 1);
    assert!(out.failed && desk.record().is_empty(), "{}", out.text);
}

/// Where a key goes depends on the cursor, and a press on what isn't known to be a file or a folder could open one.
#[test]
fn keys_and_what_could_open_a_file_go_nowhere_as_before() {
    for (verb, target) in [
        ("press", "return"),
        ("press", "delete"),
        ("press", "cmd+backspace"),
        ("press", "cmd+down"),
        ("click", "way"),
    ] {
        let desk = desk(&[another]);
        let row = desk.fake.world().apps[0].id(ROW);
        desk.fake.world().apps[0].focus = Some(row);
        let out = desk.does(&[(verb, target, "")]);
        assert!(out.failed && asked(&desk).is_empty() && desk.record().is_empty(), "{target}: {}", out.text);
        assert_eq!(chosen(&desk), THEIRS, "{target}");
    }
}
