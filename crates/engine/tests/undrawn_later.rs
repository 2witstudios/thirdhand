//! What was chosen in a page's dialog waits for the button that commits it. If the page is no longer drawn after a step,
//! nobody knows what became of the dialog: so nothing there is over, and the page isn't taken for one that keeps by itself.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::dialog::{PHONE, asked, dialog, inside_it, page, site};
use common::odd::Odd;
use common::{Desk, allows};
use engine::rules::What;
use engine::{Engine, Limits};
use hands::fake::{Does, Fake, w};
use hands::{Action, Hands, Place, Role};

const OFF: &str = "the display is off, so the browser isn't drawing it";
/// Named by a question as not asked about until now.
const WAITS: &str = "until now: “Store release” on";
const RELEASE: (&str, &str, &str) = ("click", "Store release", "");

/// The browser's window has no page that can be read, or it has it again.
fn drawn(fake: &Fake, is: bool) {
    let mut world = fake.world();
    let app = &mut world.apps[0];
    let window = app.widgets[0].control.id;
    app.pageless = if is { vec![] } else { vec![(window, Some(OFF))] };
}

/// The same desk, where the page is no longer drawn from the moment that this is clicked.
fn until_clicked(desk: Desk, name: &'static str, goes: bool) -> Desk {
    let act = Box::new(move |fake: &Fake, permit: engine::guard::Permit, until| {
        let clicked = matches!(permit.action(), Action::Press(c) if c.label == name);
        let done = fake.act(permit, until);
        if goes && clicked {
            drawn(fake, false);
        }
        done
    });
    let engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
    Desk { engine, ..desk }
}

/// Nobody saw whether "Cancel" ended it, and what the person did since isn't known either. So it is asked about.
#[test]
fn a_dialog_that_goes_with_its_page_ends_nothing() {
    for (page_goes, another) in [(true, true), (true, false), (false, true)] {
        let mut all = dialog();
        all[5] = inside_it(w(Role::Button, "Cancel")).does((3..10).map(|id| Does::Show(id, false)).collect());
        all.push(w(Role::Button, "Finish it"));
        all.push(w(Role::Button, "New Tab"));
        let mut desk = until_clicked(page(all), "Cancel", page_goes);
        // So that no question about "Cancel" names it already.
        desk.caller.kept.push(allows("unclear", Some(What::Unclear), site()));
        assert_eq!(asked(&desk, &[RELEASE]), [], "it waits");
        // That one is the browser's own.
        desk.fake.world().apps[0].nth(11).unwrap().control.place = Place::default();
        desk.does(&[("click", "Cancel", "")]);
        if another {
            desk.does(&[("click", "New Tab", "")]);
        }
        assert_eq!(desk.fake.world().journal.len(), 2 + usize::from(another), "all was done");
        drawn(&desk.fake, true);
        let all = asked(&desk, &[("click", "Finish it", "")]);
        assert_eq!(all.iter().any(|(_, what)| what.contains(WAITS)), page_goes, "{all:?}");
    }
}

#[test]
fn a_button_that_goes_with_its_page_is_no_sign_that_the_page_keeps_by_itself() {
    for page_goes in [true, false] {
        let mut all = dialog();
        all[1] = all[1].clone().does(vec![Does::Show(9, false)]);
        let desk = until_clicked(page(all), "Phone", page_goes);
        desk.does(&[PHONE]);
        assert_eq!(desk.fake.world().journal.len(), 1, "it was done");
        drawn(&desk.fake, true);
        desk.fake.world().apps[0].nth(9).unwrap().hidden = false;
        // On a page that keeps by itself the next choice is asked about at once.
        let all = asked(&desk, &[RELEASE]);
        assert_eq!(all.is_empty(), page_goes, "{all:?}");
    }
}

/// Its window can come back with another page in it. On another website nothing is named that was chosen on the first, and it
/// is named on the first if that comes back. Two pages of one website are the same to the engine, which knows no address: there
/// it is named once more, rather than lost.
#[test]
fn a_choice_is_named_on_its_own_website_alone() {
    for (other, named) in [("https://other.example.org/", false), ("https://example.com/elsewhere", true)] {
        let mut all = dialog();
        all.push(w(Role::Button, "Finish it"));
        let mut desk = until_clicked(page(all), "Cancel", true);
        desk.caller.kept.push(allows("unclear", Some(What::Unclear), site()));
        assert_eq!(asked(&desk, &[RELEASE]), [], "it waits");
        desk.does(&[("click", "Cancel", "")]);
        let to = |place: &dyn Fn(&Place) -> Place| {
            for widget in &mut desk.fake.world().apps[0].widgets {
                widget.control.place = place(&widget.control.place);
            }
        };
        let own: Vec<Place> =
            desk.fake.world().apps[0].widgets.iter().map(|w| w.control.place.clone()).collect();
        to(&|p| if p.is_page() { Place::page(other, None) } else { p.clone() });
        drawn(&desk.fake, true);
        let there = asked(&desk, &[("click", "Finish it", "")]);
        assert_eq!(there.iter().any(|(_, what)| what.contains("Store release")), named, "{other}: {there:?}");
        // Its question there has named it, and it was a yes.
        if named {
            continue;
        }
        for (widget, own) in desk.fake.world().apps[0].widgets.iter_mut().zip(&own) {
            widget.control.place = own.clone();
        }
        let back = asked(&desk, &[("click", "Finish it", "")]);
        assert!(back.iter().any(|(_, what)| what.contains(WAITS)), "{other}: {back:?}");
    }
}

/// If it never comes back, the receipt of the call that chose it says that nobody was asked, and that nothing saved it.
#[test]
fn a_page_that_never_comes_back_leaves_the_choice_in_the_receipt() {
    let desk = until_clicked(page(dialog()), "Cancel", true);
    let out = desk.does(&[RELEASE, ("click", "Cancel", "")]);
    let first = out.text.lines().find(|l| l.starts_with("1. ")).unwrap_or_default();
    assert!(first.contains("the person wasn't asked about it"), "{}", out.text);
    assert!(out.text.contains(OFF), "{}", out.text);
}
