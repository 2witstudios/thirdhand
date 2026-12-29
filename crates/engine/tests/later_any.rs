//! Whatever is done in a page's dialog, and in whatever order: nothing chosen there is ever committed, and no file given
//! to it, before a question has named it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::dialog::{dialog, inside_it, off, page};
use common::form::{PAGE, Step};
use common::odd::Odd;
use common::{Desk, step};
use engine::guard::Permit;
use engine::{Call, Engine, Limits};
use hands::fake::{Does, Fake, Opens, Widget, w};
use hands::{Action, Hands, Id, Place, Role};

const FILE: &str = "/made-up/papers/taxes.pdf";
/// What can be done, each with what the question for it calls it if it is a choice.
const ALL: [(Step, Option<&str>); 10] = [
    (("click", "Phone", ""), Some("“Phone”")),
    (("click", "Store release", ""), Some("“Store release”")),
    (("choose", "Bundle", "Second"), Some("“Second”")),
    (("click", "More", ""), None),
    (("click", "Create", ""), None),
    (("click", "Cancel", ""), None),
    (("click", "New", ""), None),
    (("click", "Open", ""), None),
    (("click", "Tablet", ""), Some("“Tablet”")),
    (("open", "Lunch", ""), None),
];
const MORE: usize = 3;
const CREATE: usize = 4;
const CANCEL: usize = 5;
const NEW: usize = 6;
const OPEN: usize = 7;
const TABLET: usize = 8;
const LUNCH: usize = 9;

/// What is odd about it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Odds {
    None,
    /// The person stops it as soon as something is clicked.
    Stops,
    /// The button works only in front.
    Shy,
    /// "Keep editing" shows the last page, without what was chosen before.
    Back,
    /// "Tablet" has the page turn "Phone", and a double click on "Lunch" commits it all.
    Turns,
}

/// The dialog with a second page, a button that brings it back, and the system's window for a file, which stays.
fn form(odds: Odds) -> Desk {
    let mut all = dialog();
    let turns = odds == Odds::Turns;
    // The dialog is 3 to 9, and these stand in it as well.
    let last = if turns { 13 } else { 11 };
    let show = |ids: &[u64], on| ids.iter().map(|id| Does::Show(*id, on)).collect::<Vec<_>>();
    let whole: Vec<u64> = (3..last).collect();
    // "More" shows the last page, without what was chosen before.
    let page_one: Vec<u64> = (4..8).chain(10..last).collect();
    all.push(inside_it(w(Role::Button, "More")).does(show(&page_one, false)));
    all[5] = inside_it(w(Role::Button, "Cancel")).does(show(&whole, false));
    all[6] = inside_it(w(Role::Button, "Create")).does(show(&whole, false));
    all[6].shy = odds == Odds::Shy;
    if turns {
        all.push(inside_it(off(w(Role::Checkbox, "Tablet"))).does(vec![Does::Flip(4)]));
        all.push(inside_it(w(Role::Row, "Lunch")).does(show(&whole, false)));
    }
    let back = if odds == Odds::Back { &[3, 8, 9][..] } else { &whole };
    all.push(w(Role::Button, "New").does(show(back, true)));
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
    app.opens = Some(Opens { by: (21, 22), disk, page: Some(Place::page(PAGE, None)), ..Opens::default() });
    drop(world);
    desk
}

/// Does these, in a call each or all in one, and goes by what was asked and what the page was told.
fn holds(steps: &[usize], together: bool, odds: Odds) -> usize {
    let (stop, mut desk) = (Arc::new(AtomicBool::new(false)), form(odds));
    let clicked = Arc::clone(&stop);
    let act = Box::new(move |fake: &Fake, permit: Permit, until| {
        let chosen = matches!(permit.action(), Action::Press(c) if c.tick.is_some());
        clicked.store(chosen && odds == Odds::Stops, Ordering::SeqCst);
        fake.act(permit, until)
    });
    desk.engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
    let does: Vec<Step> = steps.iter().map(|i| ALL[*i].0).collect();
    let calls: Vec<&[Step]> = if together { vec![&does[..]] } else { does.chunks(1).collect() };
    let mut said = Vec::new();
    for call in calls {
        let cancelled = || stop.load(Ordering::SeqCst);
        let which = Call { caller: desk.caller.clone(), person: &desk.person, cancelled: &cancelled };
        let out = desk.engine.act(&which, "Browser", &call.iter().map(|s| step(*s)).collect());
        // What was clicked is done by the next call, though nobody saw it.
        stop.store(false, Ordering::SeqCst);
        desk.fake.pass(Duration::from_secs(1));
        assert!(!out.failed, "{odds:?} {does:?}: {}", out.text);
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
        } else if [CREATE, OPEN, LUNCH].contains(&i) {
            let button = match i {
                CREATE => "click “Create”",
                LUNCH => "open “Lunch”",
                _ => "give the website the file",
            };
            let what = left.find(|what| what.contains(button));
            let what =
                what.unwrap_or_else(|| panic!("{does:?}: nobody was asked at {button}, {odds:?}: {asked:?}"));
            for name in open.drain(..) {
                assert!(what.contains(name), "{odds:?} {does:?}: {name} isn't in {what}");
            }
        }
    }
    let waits = said.iter().filter(|text| text.contains("no button has saved it yet")).count();
    assert!(!together || open.is_empty() || waits == 1, "{does:?}: {said:?}");
    asked.len()
}

/// Whether the page is ready for the next of them: 0 closed, 1 the first page, 2 the last.
fn after(at: usize, step: usize, odds: Odds) -> Option<usize> {
    match (at, step) {
        (0, NEW) if odds == Odds::Back => Some(2),
        (0, NEW) => Some(1),
        (0, OPEN) => Some(0),
        (1, MORE) => Some(2),
        (1 | 2, CREATE | CANCEL) => Some(0),
        (1 | 2, OPEN) => Some(at),
        (1, 0..MORE) => Some(1),
        (1, TABLET) if odds == Odds::Turns => Some(1),
        (1, LUNCH) if odds == Odds::Turns => Some(0),
        _ => None,
    }
}

/// Every list of these of up to so many. How many there were, and how many questions.
fn every(odds: Odds, long: usize) -> (usize, usize) {
    let (mut tried, mut asked) = (0, 0);
    let mut lists = vec![(vec![], 1)];
    for _ in 0..long {
        lists = lists
            .iter()
            .flat_map(|(steps, at): &(Vec<usize>, usize)| {
                (0..ALL.len()).filter_map(move |i| Some(([&steps[..], &[i]].concat(), after(*at, i, odds)?)))
            })
            .collect();
        for (steps, _) in &lists {
            // A stop would end the list.
            let calls = if odds == Odds::Stops { &[false][..] } else { &[true, false] };
            asked += calls.iter().map(|together| holds(steps, *together, odds)).sum::<usize>();
            tried += calls.len();
        }
    }
    (tried, asked)
}

#[test]
fn nothing_is_committed_that_no_question_named() {
    let (tried, asked) = every(Odds::None, 4);
    assert!(tried > 500 && asked > 500, "{tried} tried, {asked} questions");
}

#[test]
fn nor_past_a_stop() {
    let (tried, asked) = every(Odds::Stops, 3);
    assert!(tried > 50 && asked > 20, "{tried} tried, {asked} questions");
}

#[test]
fn nor_by_a_button_that_needs_the_front() {
    let (tried, asked) = every(Odds::Shy, 3);
    assert!(tried > 100 && asked > 50, "{tried} tried, {asked} questions");
}

#[test]
fn nor_from_a_dialog_that_comes_back_otherwise() {
    let (tried, asked) = every(Odds::Back, 4);
    assert!(tried > 500 && asked > 300, "{tried} tried, {asked} questions");
}

#[test]
fn nor_where_the_page_turns_another() {
    let (tried, asked) = every(Odds::Turns, 4);
    assert!(tried > 500 && asked > 500, "{tried} tried, {asked} questions");
}
