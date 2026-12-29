//! A page that may be old in an app that is no browser, and a browser's window that lies all under others.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/pageless.rs"]
mod pageless;

use std::sync::atomic::Ordering;

use common::Desk;
use engine::rules::Level;
use engine::{COVERED, MINIMISED};
use hands::fake::{Does, Item, w};
use hands::{Kind, Role};
use pageless::*;

const NOT: &str = "the browser isn't drawing it";

/// An app with a field and a button of its own beside a page that isn't told, for a person who would say yes to anything.
fn app(kind: Kind, level: Level, why: &'static str) -> Desk {
    let own = vec![w(Role::Window, "Chat"), w(Role::Field, "Search"), does(w(Role::Button, "Settings"), 1)];
    let theirs = vec![page(), w(Role::Area, "Message").at(SHOP)];
    let desk = desk(level, [own, theirs].concat()).without_never();
    desk.person.yes.store(true, Ordering::SeqCst);
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.app.kind = kind;
    app.widgets.iter_mut().filter(|w| w.control.in_page()).for_each(|w| w.hidden = true);
    app.pageless = vec![(app.widgets[0].control.id, Some(why))];
    app.items.push(Item {
        path: vec!["File".into(), "Send Message".into()],
        keys: None,
        does: vec![Does::Record("done".into())],
        shy: false,
    });
    drop(world);
    desk
}

#[test]
fn no_key_or_menu_item_goes_into_such_a_page() {
    for kind in [Kind::Ordinary, Kind::Messenger] {
        for level in [Level::Ask, Level::Full] {
            for step in [RETURN, ("press", "cmd+return", ""), ("menu", "File > Send Message", "")] {
                // The cursor is in the page, and then nobody can tell where it is.
                for in_page in [true, false] {
                    let desk = app(kind, level, NOT);
                    let area = desk.fake.world().apps[0].widgets[4].control.id;
                    desk.fake.world().apps[0].focus = in_page.then_some(area);
                    let out = desk.does(&[step]);
                    let row = format!("{kind:?}, {step:?}, cursor in it {in_page}: {}", out.text);
                    assert!(out.failed && receipt(&out).contains(NOT), "{row}");
                    assert!(desk.fake.world().journal.is_empty() && desk.record().is_empty(), "{row}");
                    assert!(desk.asked().is_empty(), "{row}: {:?}", desk.asked());
                }
            }
        }
    }
}

/// Only the page isn't used. The app's own button, and a key into its own field, go on.
#[test]
fn what_is_the_apps_own_goes_on() {
    for kind in [Kind::Ordinary, Kind::Messenger] {
        let desk = app(kind, Level::Full, NOT);
        let out = desk.does(&[("click", "Settings", "")]);
        assert!(!out.failed && desk.record() == ["done"], "{}", out.text);
        let desk = app(kind, Level::Full, NOT);
        let field = desk.fake.world().apps[0].widgets[1].control.id;
        desk.fake.world().apps[0].focus = Some(field);
        let out = desk.does(&[RETURN]);
        assert!(!desk.fake.world().journal.is_empty(), "{}", out.text);
    }
}

/// A browser with one window in sight, whose page is told, and one that lies under it.
fn two(level: Level, why: Option<&'static str>) -> Desk {
    let pay = does(w(Role::Button, "Pay now").at(SHOP), 1);
    let other = if why.is_some() { vec![w(Role::Window, "")] } else { Vec::new() };
    let desk = desk(level, [bar("shop.example"), vec![page(), pay], other].concat()).without_never();
    desk.person.yes.store(true, Ordering::SeqCst);
    let mut world = desk.fake.world();
    let window = world.apps[0].widgets.last().unwrap().control.id;
    world.apps[0].pageless = why.map(|why| (window, Some(why))).into_iter().collect();
    drop(world);
    desk
}

#[test]
fn a_covered_window_costs_the_one_in_sight_nothing() {
    for level in [Level::Ask, Level::Full] {
        for step in [("click", "Pay now", ""), ("click", "Back", ""), ("click", "Downloads", "")] {
            let does = |why| {
                let desk = two(level, why);
                let out = desk.does(&[step]);
                (desk.asked(), desk.fake.world().journal.len(), receipt(&out).to_owned())
            };
            assert_eq!(does(Some(COVERED)), does(None), "{step:?}");
        }
        // With the cursor in the one in sight a key is about that one.
        let keys = |why| {
            let desk = at_field(two(level, why));
            let out = desk.does(&[("press", "cmd+r", "")]);
            (desk.asked(), desk.fake.world().journal.len(), receipt(&out).to_owned())
        };
        assert_eq!(keys(Some(COVERED)), keys(None));
    }
}

/// Unlike a minimised one it can have the cursor, so a key that nobody knows the way of isn't pressed.
#[test]
fn a_key_that_may_go_to_the_covered_window_is_not_pressed() {
    for level in [Level::Ask, Level::Full] {
        for (focus, step) in [(None, RETURN), (Some(99), RETURN), (None, ("press", "cmd+r", ""))] {
            let desk = two(level, Some(COVERED));
            desk.fake.world().apps[0].focus = focus.map(engine::view::Id);
            let out = desk.does(&[step]);
            assert!(out.failed && receipt(&out).contains(COVERED), "{focus:?}, {step:?}: {}", out.text);
            assert!(desk.fake.world().journal.is_empty() && desk.asked().is_empty(), "{:?}", desk.asked());
        }
    }
}

#[test]
fn only_a_minimised_page_has_the_front_as_its_way_on() {
    for why in [COVERED, MINIMISED, NOT] {
        let desk = app(Kind::Browser, Level::Full, why);
        let line = receipt(&desk.does(&[("press", "cmd+r", "")])).to_owned();
        assert!(line.contains(why) && line.contains("Nothing was done"), "{line}");
        assert_eq!(
            [
                line.contains("`front`"),
                line.contains("A piece of its window has to be in sight"),
                line.contains("A new tab"),
            ],
            [why == MINIMISED, why == COVERED, why == NOT],
            "{line}"
        );
    }
}

/// Two windows of such an app, one with its page told. Without a cursor nobody knows which of them hears the key.
#[test]
fn a_page_that_is_told_beside_it_does_not_vouch_for_the_key() {
    for level in [Level::Ask, Level::Full] {
        for step in [RETURN, ("press", "cmd+return", "")] {
            let desk = two(level, Some(NOT));
            desk.fake.world().apps[0].app.kind = Kind::Ordinary;
            let out = desk.does(&[step]);
            assert!(out.failed && receipt(&out).contains(NOT), "{step:?}: {}", out.text);
            assert!(desk.fake.world().journal.is_empty() && desk.asked().is_empty(), "{:?}", desk.asked());
        }
    }
}
