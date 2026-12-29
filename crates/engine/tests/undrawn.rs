//! A page that its browser isn't drawing, as with the display off, would be told as it was before. So the platform leaves
//! it out and says why. Nobody is asked about it, nothing is done in it, and the agent hears the reason.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/pageless.rs"]
mod pageless;

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::Level;
use hands::fake::{Does, Widget, w};
use hands::{Role, Tick};
use pageless::*;
use serde_json::json;

const OFF: &str = "the display is off, so the browser isn't drawing it";
const SAYS: &str = "A window of this app has no page that can be read: the display is off, so the browser isn't \
                    drawing it. There may be more in it than is told here.";

/// The browser's window without its page, for a person who would say yes to anything.
fn undrawn(level: Level) -> Desk {
    let desk = desk(level, bar("shop.example")).without_never();
    hide(&desk);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

/// What the agent hears of its one step.
fn receipt(out: &engine::Outcome) -> &str {
    out.text.lines().find(|line| line.starts_with("1. ")).unwrap()
}

fn hide(desk: &Desk) {
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.widgets.iter_mut().filter(|w| w.control.in_page()).for_each(|w| w.hidden = true);
    app.pageless = vec![(app.widgets[0].control.id, Some(OFF))];
}

#[test]
fn a_look_says_why_and_asks_nobody() {
    for level in [Level::Ask, Level::Full] {
        for filter in [None, Some("back"), Some("balance")] {
            let desk = undrawn(level);
            let out = desk.engine.look(&desk.call(), Some("App"), None, filter).text;
            assert!(out.contains(SAYS) && !out.contains(UNTOLD), "{filter:?}: {out}");
            assert!(desk.asked().is_empty(), "{:?}", desk.asked());
        }
    }
}

#[test]
fn what_is_about_the_page_is_not_done_and_nobody_is_asked() {
    for level in [Level::Ask, Level::Full] {
        for step in [
            ("click", "Downloads", ""),
            ("click", "Share", ""),
            ("click", "Reload this page", ""),
            ("click", "Pay now", ""),
            ("press", "cmd+r", ""),
            ("press", "cmd+s", ""),
            ("press", "return", ""),
            ("press", "x", ""),
            ("wait", "Paid", ""),
        ] {
            let desk = undrawn(level);
            let out = desk.does(&[step]);
            assert!(out.failed && receipt(&out).contains(OFF), "{step:?}: {}", out.text);
            assert!(desk.fake.world().journal.is_empty(), "{step:?}: {}", out.text);
            assert!(desk.asked().is_empty(), "{step:?}: {:?}", desk.asked());
        }
    }
}

/// What leaves the page or closes it would lose what is in it. Whoever is asked reads that it couldn't be read.
#[test]
fn leaving_such_a_page_is_as_with_one_that_is_missing() {
    for step in [("click", "Back", ""), ("press", "cmd+w", "")] {
        let does = |why: Option<&'static str>| {
            let desk = undrawn(Level::Ask);
            desk.fake.world().apps[0].pageless[0].1 = why;
            let out = desk.does(&[step]);
            (desk.asked(), desk.fake.world().journal.len(), out.failed)
        };
        assert_eq!(does(Some(OFF)), does(None), "{step:?}");
    }
}

#[test]
fn the_rest_of_the_window_works() {
    for step in [("click", "New Tab", ""), ("press", "cmd+t", ""), ("press", "cmd+l", "")] {
        let desk = undrawn(Level::Full);
        let out = desk.does(&[step]);
        assert!(!desk.fake.world().journal.is_empty(), "{step:?}: {}", out.text);
        assert!(desk.asked().is_empty(), "{step:?}: {:?}", desk.asked());
    }
}

fn with(page_has: Widget) -> Desk {
    let desk = desk(Level::Ask, [bar("shop.example"), vec![page(), page_has]].concat()).without_never();
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

/// The display goes off while they think.
struct Leaves<'a>(&'a Desk, Mutex<Vec<String>>);

impl Ask for Leaves<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.what.clone());
        self.0.fake.pass(Duration::from_secs(1));
        hide(self.0);
        Said::Once
    }
}

#[test]
fn a_yes_does_nothing_in_a_page_that_went_meanwhile() {
    // A button of the page's, and one of the browser's that is about it.
    for target in ["Pay now", "Downloads"] {
        let desk = with(does(w(Role::Button, "Pay now").at(SHOP), 1));
        let person = Leaves(&desk, Mutex::default());
        let call = Call { person: &person, ..desk.call() };
        let out = desk.engine.act(&call, "App", &json!([{"do": "click", "target": target}]));
        assert_eq!(person.1.lock().unwrap().len(), 1, "{}", out.text);
        assert!(out.failed && receipt(&out).contains(OFF) && desk.record().is_empty(), "{}", out.text);
    }
}

/// It goes just after a tick. Nobody knows then whether that is on.
#[test]
fn a_page_that_goes_proves_nothing() {
    let mut tick = w(Role::Checkbox, "Large text").at(SHOP);
    tick.control.tick = Some(Tick::Off);
    let desk = with(tick.does(vec![Does::Show(8, false), Does::Show(9, false)]));
    let window = desk.fake.world().apps[0].widgets[0].control.id;
    desk.fake.world().apps[0].pageless = vec![(window, Some(OFF))];
    let out = desk.does(&[("click", "Large text", "")]);
    assert_eq!(desk.fake.world().journal.len(), 1, "{}", out.text);
    assert!(out.text.contains("SENT, NOT CONFIRMED") && out.text.contains(SAYS), "{}", out.text);
    assert!(!out.text.contains("didn't change"), "{}", out.text);
}
