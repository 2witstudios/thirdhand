//! A browser's window that the person minimised beside others. It costs those nothing, and what ends them all counts it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/pageless.rs"]
mod pageless;

use std::sync::atomic::Ordering;

use common::Desk;
use engine::rules::Level;
use engine::{MINIMISED, MINIMISED_AND_OFF};
use hands::Role;
use hands::fake::{Does, w};
use pageless::*;

const OFF: &str = "the display is off, so the browser isn't drawing it";

/// The browser's window without its page, for a person who would say yes to anything.
fn undrawn(level: Level) -> Desk {
    let desk = desk(level, bar("shop.example")).without_never();
    hide(&desk);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

fn hide(desk: &Desk) {
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.widgets.iter_mut().filter(|w| w.control.in_page()).for_each(|w| w.hidden = true);
    app.pageless = vec![(app.widgets[0].control.id, Some(OFF))];
}

/// Two windows of an app, the second one minimised.
fn beside(mut desk: Desk) -> Desk {
    desk = desk.without_never();
    desk.person.yes.store(true, Ordering::SeqCst);
    let mut world = desk.fake.world();
    let window = world.apps[0].widgets.last().unwrap().control.id;
    world.apps[0].pageless = vec![(window, Some(MINIMISED))];
    drop(world);
    desk
}

/// Another window beside it is minimised, and stays so. That changes nothing for the page that is drawn.
#[test]
fn a_minimised_window_costs_the_others_nothing() {
    let page = || {
        vec![page(), does(w(Role::Button, "Pay now").at(SHOP), 1), does(w(Role::Button, "Next").at(SHOP), 1)]
    };
    for (level, why) in
        [Level::Ask, Level::Full].iter().flat_map(|l| [(*l, MINIMISED), (*l, MINIMISED_AND_OFF)])
    {
        for step in [
            ("click", "Pay now", ""),
            ("click", "Next", ""),
            ("click", "Back", ""),
            ("click", "Downloads", ""),
            ("click", "New Tab", ""),
            ("press", "cmd+r", ""),
            ("press", "cmd+t", ""),
            ("press", "cmd+w", ""),
            ("press", "x", ""),
            ("type", "Address and search bar", "https://shop.example/cart"),
        ] {
            let does = |beside: bool| {
                let other = if beside { vec![w(Role::Window, "")] } else { Vec::new() };
                let desk = desk(level, [bar("shop.example"), page(), other].concat()).without_never();
                desk.person.yes.store(true, Ordering::SeqCst);
                if beside {
                    let mut world = desk.fake.world();
                    let window = world.apps[0].widgets.last().unwrap().control.id;
                    world.apps[0].pageless = vec![(window, Some(why))];
                }
                let out = desk.does(&[step]);
                (desk.asked(), desk.fake.world().journal.len(), receipt(&out).to_owned())
            };
            assert_eq!(does(true), does(false), "{step:?}");
        }
    }
    // By itself it is as any other, and the way to it is another.
    let desk = undrawn(Level::Full);
    desk.fake.world().apps[0].pageless[0].1 = Some(MINIMISED);
    let out = desk.does(&[("click", "Back", "")]);
    assert!(out.failed && receipt(&out).contains("`front`") && desk.asked().is_empty(), "{}", out.text);
}

/// Quitting ends the page in the minimised window too, whatever was typed there.
#[test]
fn what_reaches_every_window_counts_a_minimised_one() {
    for level in [Level::Ask, Level::Full] {
        for step in [
            ("press", "cmd+q", ""),
            ("press", "cmd+alt+w", ""),
            ("click", "Quit Browser", ""),
            ("click", "Exit", ""),
            ("click", "Close all windows", ""),
        ] {
            for cursor in [false, true] {
                let own = ["Quit Browser", "Exit", "Close all windows"]
                    .map(|l| does(w(Role::Button, l), 1))
                    .to_vec();
                let all = [bar("shop.example"), own, vec![page(), w(Role::Window, "")]].concat();
                let mut desk = beside(desk(level, all));
                if cursor {
                    desk = at_field(desk);
                }
                let out = desk.does(&[step]);
                assert!(out.failed && receipt(&out).contains(MINIMISED), "{step:?}: {}", out.text);
                assert!(desk.fake.world().journal.is_empty() && desk.asked().is_empty(), "{step:?}");
            }
        }
    }
}

/// The same where a dialog asks about it. Any other question has nothing to do with that window.
#[test]
fn a_dialog_about_every_window_counts_a_minimised_one() {
    for (says, counts) in [("Quit without saving?", true), ("Delete “Lunch”?", false)] {
        let dialog = vec![w(Role::Dialog, says), does(w(Role::Button, "Delete"), 1)];
        let all = [vec![w(Role::Window, "Notes")], dialog, vec![w(Role::Window, "")]].concat();
        let desk = beside(desk(Level::Ask, all));
        desk.fake.world().apps[0].app.kind = hands::Kind::Ordinary;
        desk.does(&[("click", "Delete", "")]);
        let asked = desk.asked();
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0].contains("has no page that can be read"), counts, "{asked:?}");
    }
}

/// The person minimises the one window while the agent's step in the other one ends a form there.
#[test]
fn minimising_a_window_ends_nothing_that_was_chosen_there() {
    let form = vec![w(Role::Checkbox, "Public").at(SHOP), does(w(Role::Button, "Save").at(SHOP), 1)];
    let goes =
        [7, 8, 9].into_iter().map(|id| Does::Show(id + 1, false)).chain([Does::Show(19, false)]).collect();
    let other = vec![page(), w(Role::Button, "Cancel").at(SHOP).does(goes)];
    let desk =
        desk(Level::Ask, [bar("shop.example"), vec![page()], form, bar("shop.example"), other].concat())
            .without_never();
    desk.person.yes.store(true, Ordering::SeqCst);
    let ids: Vec<_> =
        desk.fake.world().apps[0].widgets.iter().map(|w| (w.control.id, w.control.label.clone())).collect();
    assert!(ids[18].1 == "Cancel" && ids[8].1 == "Public", "{ids:?}");
    assert!(!desk.does(&[("click", "Public", "")]).failed);
    desk.fake.world().apps[0].pageless = vec![(ids[0].0, Some(MINIMISED))];
    let out = desk.does(&[("click", "Cancel", "")]);
    assert_eq!(desk.fake.world().journal.len(), 2, "{}", out.text);
    desk.person.asked.lock().unwrap().clear();
    back_again(&desk);
    // The form is at its next page, where that isn't in sight.
    desk.fake.world().apps[0].widgets[8].hidden = true;
    desk.does(&[("click", "Save", "")]);
    assert!(desk.asked().iter().any(|what| what.contains("“Public”")), "{:?}", desk.asked());
}

/// A word for quitting that is in no list: it counts only its own window, but it never runs unasked.
#[test]
fn an_unknown_word_for_quitting_is_asked_about() {
    for label in ["Lopeta", "Fluxor all"] {
        for step in [("menu", "", ""), ("click", label, "")] {
            let own = vec![does(w(Role::Button, label), 1), page(), w(Role::Window, "")];
            let desk = beside(desk(Level::Ask, [bar("shop.example"), own].concat()));
            desk.person.yes.store(false, Ordering::SeqCst);
            let item = hands::fake::Item {
                path: vec!["File".into(), label.into()],
                keys: None,
                does: vec![Does::Record("done".into())],
                shy: false,
            };
            desk.fake.world().apps[0].items.push(item);
            let path = format!("File > {label}");
            let step = if step.0 == "menu" { ("menu", path.as_str(), "") } else { step };
            let out = desk.does(&[step]);
            // A button of the browser's own that nobody knows may name a page, so the agent isn't even told of it.
            assert_eq!(desk.asked().len(), usize::from(step.0 == "menu"), "{step:?}: {}", out.text);
            assert!(out.failed && desk.record().is_empty(), "{step:?}: {}", out.text);
        }
    }
}

/// To have it in front helps only if the display is on. Else it has to wait.
#[test]
fn with_the_display_off_nobody_is_sent_to_the_front() {
    for (why, front) in [(MINIMISED, true), (MINIMISED_AND_OFF, false)] {
        let own = undrawn(Level::Full);
        own.fake.world().apps[0].pageless[0].1 = Some(why);
        let line = receipt(&own.does(&[("click", "Back", "")])).to_owned();
        assert!(line.contains(why) && line.contains("Nothing was done"), "{line}");
        assert_eq!(
            (line.contains("`front`"), line.contains("it has to wait until its page is drawn")),
            (front, !front),
            "{line}"
        );
    }
}

/// A menu's window has no page, so any page that is missing counts for it. A minimised window's doesn't.
#[test]
fn a_menu_beside_a_minimised_window_works_as_ever() {
    for (why, works) in [(MINIMISED, true), (MINIMISED_AND_OFF, true), (OFF, false)] {
        let menu = vec![w(Role::Window, ""), does(w(Role::Button, "Reload"), 1)];
        let all = [bar("shop.example"), vec![page()], menu, vec![w(Role::Window, "")]].concat();
        let desk = beside(desk(Level::Full, all));
        desk.fake.world().apps[0].pageless[0].1 = Some(why);
        let out = desk.does(&[("click", "Reload", "")]);
        assert_eq!(
            (out.failed, desk.fake.world().journal.is_empty()),
            (!works, !works),
            "{why}: {}",
            out.text
        );
    }
}
