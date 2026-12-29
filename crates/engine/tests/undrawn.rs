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
use engine::guard::{Ask, Question, Said};
use engine::rules::Level;
use engine::{Call, MINIMISED};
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

/// What was typed there would be lost, and nobody could be told what. So it isn't left, and nobody is asked.
#[test]
fn such_a_page_is_not_left_nor_closed() {
    for level in [Level::Ask, Level::Full] {
        for step in [
            ("click", "Back", ""),
            ("press", "cmd+w", ""),
            ("type", "Address and search bar", "https://shop.example/cart"),
            RETURN,
        ] {
            let desk = at_field(undrawn(level));
            let out = desk.does(&[step]);
            let line = receipt(&out);
            assert!(
                out.failed && line.contains(OFF) && line.contains("A new tab may work"),
                "{step:?}: {line}"
            );
            assert!(
                desk.fake.world().journal.is_empty() && desk.asked().is_empty(),
                "{step:?}: {:?}",
                desk.asked()
            );
        }
    }
}

/// Another window beside it is minimised, and stays so. That changes nothing for the page that is drawn.
#[test]
fn a_minimised_window_costs_the_others_nothing() {
    let page = || {
        vec![page(), does(w(Role::Button, "Pay now").at(SHOP), 1), does(w(Role::Button, "Next").at(SHOP), 1)]
    };
    for level in [Level::Ask, Level::Full] {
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
                    world.apps[0].pageless = vec![(window, Some(MINIMISED))];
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

#[test]
fn the_rest_of_the_window_works() {
    for step in [
        ("click", "New Tab", ""),
        ("click", "Address and search bar", ""),
        ("press", "cmd+t", ""),
        ("press", "cmd+l", ""),
    ] {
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

fn back_again(desk: &Desk) {
    let mut world = desk.fake.world();
    let app = &mut world.apps[0];
    app.widgets.iter_mut().filter(|w| w.control.in_page()).for_each(|w| w.hidden = false);
    app.pageless.clear();
}

/// Two windows, one drawn and one not. The page in the other is asked about, or isn't allowed.
#[test]
fn a_page_in_another_window_is_asked_about_as_ever() {
    for host in ["https://news.example/", "https://bank.example/", ""] {
        let theirs = vec![w(Role::Page, "").at(host), w(Role::Text, "Balance 12").at(host)];
        let desk = desk(Level::Ask, [bar("shop.example"), bar(host), theirs].concat());
        let window = desk.fake.world().apps[0].widgets[0].control.id;
        desk.fake.world().apps[0].pageless = vec![(window, Some(OFF))];
        // While one website isn't allowed, one that can't be told could be that.
        let desk = if host.is_empty() { desk.without_never() } else { desk };
        desk.person.yes.store(true, Ordering::SeqCst);
        let never = host.contains("bank");
        let text = desk.look("App");
        assert!(text.contains(SAYS) && text.contains("Balance") != never, "{host}: {text}");
        assert_eq!(text.contains("not allowed: bank.example"), never, "{text}");
        let name = if host.is_empty() { UNTOLD } else { "news.example" };
        let asked = desk.asked();
        assert!(
            if never { asked.is_empty() } else { asked.len() == 1 && asked[0].contains(name) },
            "{asked:?}"
        );
    }
}

/// The page is there again. The yes was for then.
#[test]
fn a_yes_is_used_up_by_a_page_that_went() {
    let desk = with(does(w(Role::Button, "Pay now").at(SHOP), 1));
    let person = Leaves(&desk, Mutex::default());
    let call = Call { person: &person, ..desk.call() };
    for asked in [1, 2] {
        back_again(&desk);
        let out = desk.engine.act(&call, "App", &json!([{"do": "click", "target": "Pay now"}]));
        assert_eq!(person.1.lock().unwrap().len(), asked, "{}", out.text);
        assert!(out.failed && desk.record().is_empty(), "{}", out.text);
    }
}

/// A button that isn't there ends what was chosen in its form. With the page missing nobody knows whether it is there.
#[test]
fn a_page_that_goes_ends_nothing_that_was_chosen() {
    for its_own in [true, false] {
        let goes = (8..=11).map(|id| Does::Show(id, false)).collect();
        let cancel = w(Role::Button, "Cancel").at(SHOP).does(goes);
        let form = vec![page(), w(Role::Checkbox, "Public").at(SHOP), cancel];
        // A small window can ask about what is behind it. This is none.
        let rest = vec![w(Role::Text, "Shipping").at(SHOP); 40];
        let save =
            [vec![does(w(Role::Button, "Save").at(SHOP), 1)], rest, vec![w(Role::Window, "Other")]].concat();
        let desk = desk(Level::Ask, [bar("shop.example"), form, save].concat()).without_never();
        desk.person.yes.store(true, Ordering::SeqCst);
        assert!(!desk.does(&[("click", "Public", "")]).failed);
        let window = desk.fake.world().apps[0].widgets[if its_own { 0 } else { 51 }].control.id;
        desk.fake.world().apps[0].pageless = vec![(window, Some(OFF))];
        let out = desk.does(&[("click", "Cancel", "")]);
        assert_eq!(desk.fake.world().journal.len(), 2, "{}", out.text);
        desk.person.asked.lock().unwrap().clear();
        back_again(&desk);
        // The form is at its next page, where that isn't in sight.
        desk.fake.world().apps[0].widgets[8].hidden = true;
        desk.does(&[("click", "Save", "")]);
        let named = desk.asked().iter().any(|what| what.contains("“Public”"));
        assert_eq!(named, its_own, "{:?}", desk.asked());
    }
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

/// A reason beside a step that was sent never reads as if it wasn't done.
#[test]
fn a_reason_leaves_a_sent_step_sent() {
    let desk = with(
        does(w(Role::Button, "Pay now").at(SHOP), 1).does(vec![Does::Show(8, false), Does::Show(9, false)]),
    );
    let window = desk.fake.world().apps[0].widgets[0].control.id;
    desk.fake.world().apps[0].pageless = vec![(window, Some(OFF))];
    let out = desk.does(&[("click", "Pay now", "")]);
    let line = receipt(&out);
    assert_eq!(desk.fake.world().journal.len(), 1, "{line}");
    assert!(line.contains("SENT, NOT CONFIRMED") && line.contains(OFF), "{line}");
    assert!(line.contains("Check before you call it done") && !line.contains("Nothing was done"), "{line}");
}

/// Whatever was done there: with the page gone nobody knows what came of it, at once or a moment later.
#[test]
fn no_step_is_confirmed_or_failed_by_a_page_that_goes() {
    let steps = [
        (w(Role::Field, "Name"), ("type", "Name", "Ada")),
        (w(Role::Popup, "Size").offers(&["Small", "Large"]), ("choose", "Size", "Large")),
        (w(Role::Slider, "Volume").holds("10"), ("type", "Volume", "40")),
        (w(Role::Radio, "Express"), ("click", "Express", "")),
        (w(Role::Row, "Lunch"), ("click", "Lunch", "")),
        (w(Role::Button, "Next"), ("press", "return", "")),
        (w(Role::Button, "Next"), ("press", "space", "")),
        (w(Role::Button, "Next"), ("click", "Next", "")),
    ];
    for (widget, step) in steps {
        for later in [0, 1, 40, 300] {
            let goes = [8, 9].map(|id| Does::Show(id, false));
            let goes = goes.map(|does| if later == 0 { does } else { Does::Later(later, Box::new(does)) });
            let desk = with(widget.clone().at(SHOP).does(goes.to_vec()));
            let mut world = desk.fake.world();
            let app = &mut world.apps[0];
            (app.pageless, app.focus) =
                (vec![(app.widgets[0].control.id, Some(OFF))], Some(app.widgets[8].control.id));
            drop(world);
            let out = desk.does(&[step]);
            let line = receipt(&out);
            assert!(!desk.fake.world().journal.is_empty(), "{later} ms, {line}");
            // Before it went the app may have shown it.
            let shown = later > 0 && line.contains("confirmed:");
            assert!(
                shown || line.contains("SENT, NOT CONFIRMED") && line.contains(OFF),
                "{later} ms, {line}"
            );
        }
    }
}
