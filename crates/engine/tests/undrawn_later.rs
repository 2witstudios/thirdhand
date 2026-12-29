//! What was chosen in a page's dialog waits for the button that commits it. If the page is no longer drawn after a step,
//! nobody knows what became of the dialog: so nothing there is over, and the page isn't taken for one that keeps by itself.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::Desk;
use common::dialog::{PHONE, asked, dialog, inside_it, page};
use common::odd::Odd;
use engine::{Engine, Limits};
use hands::fake::{Does, Fake, w};
use hands::{Action, Hands, Role};

const OFF: &str = "the display is off, so the browser isn't drawing it";
/// Named by a question as not asked about until now.
const WAITS: &str = "until now: “Phone” on";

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
        drawn(fake, !(goes && clicked));
        done
    });
    let engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
    Desk { engine, ..desk }
}

#[test]
fn a_dialog_that_goes_with_its_page_ends_nothing() {
    for page_goes in [true, false] {
        let mut all = dialog();
        all[5] = inside_it(w(Role::Button, "Cancel")).does((3..10).map(|id| Does::Show(id, false)).collect());
        all.push(w(Role::Button, "Finish it"));
        let desk = until_clicked(page(all), "Cancel", page_goes);
        assert_eq!(asked(&desk, &[PHONE]), [], "it waits");
        desk.does(&[("click", "Cancel", "")]);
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
        let all = asked(&desk, &[("click", "Store release", "")]);
        assert_eq!(all.is_empty(), page_goes, "{all:?}");
    }
}
