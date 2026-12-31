//! A window for files that was brought somewhere for an agent and stays open: what it shows there is the person's, until they
//! let that agent look through it. And it is closed only where nobody has to be asked, or to give up the front, for it.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
mod shop;

use std::sync::atomic::Ordering;

use common::{Desk, allows};
use engine::rules::{Answer, Caller, Level, Rule, What, Where, Whose};
use shop::made::{CANCEL, Made, PHOTO, is_open, presses};
use shop::{ROW, asked};

const UNTOLD: &str = "What the window for files shows isn't told";
const TAXES: &str = "taxes 2026.pdf";

/// The window came to a folder and never to the file, and has no way to be closed.
fn stays(made: &Made, caller: Option<Caller>) -> Desk {
    let mut desk = made.desk();
    if let Some(caller) = caller {
        desk.caller = caller;
    }
    desk.caller.agent = Some(Whose::Agent("studio".into(), "one".into()));
    let mut world = desk.fake.world();
    let opens = world.apps[0].opens.as_mut().unwrap();
    (opens.way, opens.rows) = (Some(usize::MAX), vec![ROW]);
    world.apps[0].nth(CANCEL).unwrap().does.clear();
    drop(world);
    let out = made.choose(&desk);
    assert!(out.failed && is_open(&desk), "{}", out.text);
    assert!(out.text.contains("The window for files is still open."), "{}", out.text);
    desk
}

/// The ref of the only row without a name.
fn row(shown: &str) -> String {
    let one = shown.lines().find_map(|l| l.trim().strip_prefix('[')?.strip_suffix("] row"));
    one.unwrap_or_else(|| panic!("no such row: {shown}")).to_owned()
}

#[test]
fn where_we_brought_the_window_is_told_once_the_person_lets_the_agent_look() {
    let made = Made::new();
    let mut desk = stays(&made, None);
    let shown = desk.look("Browser");
    assert!(shown.contains(UNTOLD) && !shown.contains(TAXES), "{shown}");
    assert!(shown.contains("button \"Open\"") && shown.contains("button \"Cancel\""), "{shown}");
    // By its name it isn't there, so nobody learns that it is.
    let out = desk.does(&[("click", TAXES, "")]);
    assert!(out.failed && out.text.contains("No control has that label."), "{}", out.text);
    // Another agent neither, and no stop ends it.
    desk.engine.stop(true);
    desk.engine.stop(false);
    desk.caller.agent = Some(Whose::Agent("studio".into(), "two".into()));
    let shown = desk.look("Browser");
    assert!(shown.contains(UNTOLD) && !shown.contains(TAXES), "{shown}");
    // A no leaves it so.
    desk.person.asked.lock().unwrap().clear();
    desk.person.yes.store(false, Ordering::Relaxed);
    let out = desk.does(&[("click", &row(&shown), "")]);
    assert!(out.failed && !out.text.contains(TAXES), "{}", out.text);
    assert_eq!(presses(&desk, ROW), 0);
    desk.person.yes.store(true, Ordering::Relaxed);
    let out = desk.does(&[("click", &row(&desk.look("Browser")), "")]);
    let all = asked(&desk);
    assert!(all.len() == 2 && all.iter().all(|q| q.starts_with("look through your files")), "{all:?}");
    assert_eq!(presses(&desk, ROW), 1, "{}", out.text);
    let shown = desk.look("Browser");
    assert!(!shown.contains(UNTOLD) && shown.contains(TAXES), "{shown}");
    // The yes was for that agent.
    desk.caller.agent = Some(Whose::Agent("studio".into(), "one".into()));
    let shown = desk.look("Browser");
    assert!(shown.contains(UNTOLD) && !shown.contains(TAXES), "{shown}");
}

/// Who may give any file without a question may look at them too.
#[test]
fn who_may_give_every_file_sees_where_the_window_is() {
    let made = Made::new();
    let desk = stays(&made, Some(Caller::at(Level::Full)));
    assert!(desk.look("Browser").contains(TAXES));
    let mut asks = Caller::at(Level::Full);
    let rule = allows("asks", Some(What::Upload), Where::AnySite);
    asks.layers[0].rules.push(Rule { answer: Answer::Ask, ..rule });
    let shown = stays(&made, Some(asks)).look("Browser");
    assert!(shown.contains(UNTOLD) && !shown.contains(TAXES), "{shown}");
}

/// Without a row to click there is only the person.
#[test]
fn a_window_without_rows_sends_to_the_person() {
    let made = Made::new();
    let desk = stays(&made, None);
    desk.fake.world().apps[0].opens.as_mut().unwrap().rows.clear();
    let shown = desk.look("Browser");
    assert!(shown.contains("have them choose the file themselves") && !shown.contains(TAXES), "{shown}");
}

#[test]
fn a_window_that_we_brought_nowhere_is_told() {
    let made = Made::new();
    let desk = made.desk();
    assert!(!desk.does(&[("click", PHOTO, ""), ("wait", TAXES, "")]).failed);
    assert!(desk.look("Browser").contains(TAXES));
}

/// Its button works only in front: nobody is asked for that, and the browser doesn't come.
#[test]
fn closing_asks_nobody_and_does_not_come_forward() {
    let made = Made::new();
    for asks in [true, false] {
        let mut desk = made.desk();
        if asks {
            let front = allows("front", Some(What::Front), Where::AnyApp);
            desk.caller.layers[0].rules.push(Rule { answer: Answer::Ask, ..front });
        }
        let mut world = desk.fake.world();
        world.apps[0].opens.as_mut().unwrap().way = Some(usize::MAX);
        world.apps[0].nth(CANCEL).unwrap().shy = true;
        drop(world);
        let out = made.choose(&desk);
        assert!(out.borrowed.is_empty() && asked(&desk).len() == 1, "{:?} {:?}", out.borrowed, asked(&desk));
        assert!(is_open(&desk) && out.text.contains("The window for files is still open."), "{}", out.text);
    }
}
