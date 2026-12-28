//! Whatever is done in a page's dialog, and in whatever order: nothing chosen there is ever committed, and no file given
//! to it, before a question has named it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::Desk;
use common::dialog::{closes, dialog, inside_it, page};
use common::form::{PAGE, Step};
use hands::fake::{Does, Opens, Widget, w};
use hands::{Id, Place, Role};

const FILE: &str = "/made-up/papers/taxes.pdf";
/// What can be done, each with what the question for it calls it if it is a choice.
const ALL: [(Step, Option<&str>); 8] = [
    (("click", "Phone", ""), Some("“Phone”")),
    (("click", "Store release", ""), Some("“Store release”")),
    (("choose", "Bundle", "Second"), Some("“Second”")),
    (("click", "More", ""), None),
    (("click", "Create", ""), None),
    (("click", "Cancel", ""), None),
    (("click", "New", ""), None),
    (("click", "Open", ""), None),
];
const MORE: usize = 3;
const CREATE: usize = 4;
const CANCEL: usize = 5;
const NEW: usize = 6;
const OPEN: usize = 7;

/// The dialog with a second page, a button that brings it back, and the system's window for a file, which stays.
fn form() -> Desk {
    let mut all = dialog();
    // "More" shows the last page, without what was chosen before.
    let more = inside_it(w(Role::Button, "More"));
    all.push(more.does((4..8).chain([10]).map(|id| Does::Show(id, false)).collect()));
    all[5] = inside_it(w(Role::Button, "Cancel"))
        .does(closes().into_iter().chain([Does::Show(10, false)]).collect());
    all[6] = inside_it(w(Role::Button, "Create"))
        .does(closes().into_iter().chain([Does::Show(10, false)]).collect());
    all.push(w(Role::Button, "New").does((3..11).map(|id| Does::Show(id, true)).collect()));
    let desk = page(all);
    let deep = |mut c: Widget, id: u64, depth| {
        (c.control.id, c.control.depth) = (Id(1000 + id), depth);
        c
    };
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.widgets.extend([
        deep(w(Role::Dialog, "Open"), 20, 1),
        deep(w(Role::Combo, "File name:"), 21, 2).holds(FILE),
        deep(w(Role::Button, "Open"), 22, 2),
    ]);
    let disk = vec![(FILE.to_owned(), FILE.to_owned())];
    app.opens = Some(Opens { by: (21, 22), disk, page: Some(Place::page(PAGE, None)) });
    drop(world);
    desk
}

/// Does these, in a call each or all in one, and goes by what was asked and what the page was told.
fn holds(steps: &[usize], together: bool) -> usize {
    let desk = form();
    let does: Vec<Step> = steps.iter().map(|i| ALL[*i].0).collect();
    let calls: Vec<&[Step]> = if together { vec![&does[..]] } else { does.chunks(1).collect() };
    let mut said = Vec::new();
    for call in calls {
        let out = desk.does(call);
        assert!(!out.failed, "{does:?}: {}", out.text);
        said.push(out.text);
    }
    let asked: Vec<String> = desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect();
    let mut left = asked.iter();
    // What nobody was asked about, and what of it went with its dialog. That is still set when the dialog is back.
    let (mut open, mut gone): (Vec<&str>, Vec<&str>) = Default::default();
    for &i in steps {
        if let Some(name) = ALL[i].1 {
            // Asked about now or later. Here nothing makes it now.
            open.retain(|o| *o != name);
            open.push(name);
        } else if i == CANCEL {
            gone.append(&mut open);
        } else if i == NEW {
            open.append(&mut gone);
        } else if i == CREATE || i == OPEN {
            let button = if i == CREATE { "click “Create”" } else { "give the website the file" };
            let what = left.find(|what| what.contains(button));
            let what = what.unwrap_or_else(|| panic!("{does:?}: nobody was asked at {button}: {asked:?}"));
            for name in open.drain(..) {
                assert!(what.contains(name), "{does:?}: {name} isn't in {what}");
            }
        }
    }
    let waits = said.iter().filter(|text| text.contains("no button has saved it yet")).count();
    assert!(!together || open.is_empty() || waits == 1, "{does:?}: {said:?}");
    asked.len()
}

/// Whether the page is ready for the next of them: 0 closed, 1 the first page, 2 the last.
fn after(at: usize, step: usize) -> Option<usize> {
    match (at, step) {
        (0, NEW) => Some(1),
        (0, OPEN) => Some(0),
        (1, MORE) => Some(2),
        (1 | 2, CREATE | CANCEL) => Some(0),
        (1 | 2, OPEN) => Some(at),
        (1, 0..MORE) => Some(1),
        _ => None,
    }
}

#[test]
fn nothing_is_committed_that_no_question_named() {
    let (mut tried, mut asked) = (0, 0);
    let mut lists = vec![(vec![], 1)];
    for _ in 0..4 {
        lists = lists
            .iter()
            .flat_map(|(steps, at): &(Vec<usize>, usize)| {
                (0..ALL.len()).filter_map(move |i| Some(([&steps[..], &[i]].concat(), after(*at, i)?)))
            })
            .collect();
        for (steps, _) in &lists {
            asked += holds(steps, true) + holds(steps, false);
            tried += 2;
        }
    }
    assert!(tried > 500 && asked > 500, "{tried} tried, {asked} questions");
}
