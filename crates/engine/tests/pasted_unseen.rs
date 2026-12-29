//! A file on the clipboard, and a page that the platform names and doesn't show, or that comes only in front.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::Desk;
use common::odd::Odd;
use engine::risk::Risk;
use engine::{Engine, Limits};
use hands::fake::{Does, FakeApp, w};
use hands::{Action, Clipboard, Hands, Holds, Id, Role};

const PASTE: (&str, &str, &str) = ("menu", "Edit > Paste", "");
const KEY: (&str, &str, &str) = ("press", "cmd+v", "");

/// An app that is no browser, with a field of its own and one on a page that isn't told. It pastes only in front if it is `shy`.
fn chat(item: &str, holds: Holds, shy: bool) -> Desk {
    let theirs = w(Role::Area, "Message").in_page().hidden();
    let own = vec![w(Role::Window, "Chat"), w(Role::Field, "Search").holds("abc"), theirs];
    let app = FakeApp::new(1, "Chat", own).item(item, "cmd+v", vec![Does::Record("pasted".into())], shy);
    let desk = Desk::new(vec![app]);
    desk.fake.world().clipboard = Some(Clipboard { holds, count: 0 });
    desk
}

/// Whether they were asked about a file. They say no to all.
fn asked(desk: &Desk) -> bool {
    desk.person.asked.lock().unwrap().iter().any(|q| q.risk == Risk::Upload)
}

/// Wherever the cursor is. Where that isn't seen, what is known to paste is refused whatever is on the clipboard, and
/// an item whose name isn't known is asked about.
#[test]
fn a_page_that_is_missing_is_one() {
    let unknown = ("menu", "Muokkaa > Liitä", "");
    for (step, seen, goes_on) in
        [(PASTE, true, true), (KEY, true, true), (PASTE, false, false), (unknown, false, true)]
    {
        for holds in [Holds::Files, Holds::Plain] {
            let desk = chat(if step == unknown { step.1 } else { PASTE.1 }, holds, false);
            let mut world = desk.fake.world();
            let app = &mut world.apps[0];
            app.pageless = vec![(app.widgets[0].control.id, None)];
            app.focus = Some(app.widgets[if seen { 1 } else { 2 }].control.id);
            drop(world);
            let out = desk.does(&[step]);
            let file = holds == Holds::Files;
            assert_eq!(asked(&desk), file && goes_on, "{step:?} {seen} {holds:?}: {}", out.text);
            assert_eq!(desk.record().is_empty(), file || !seen, "{step:?} {seen} {holds:?}: {}", out.text);
        }
    }
}

/// Nothing says before that there is one, so nobody looked at the clipboard.
#[test]
fn a_page_that_comes_only_in_front_is_one() {
    for (comes, holds) in [(true, Holds::Files), (true, Holds::Plain), (false, Holds::Files)] {
        let mut desk = chat(PASTE.1, holds, true);
        desk.fake.world().apps[0].focus = Some(Id(1002));
        let act = Box::new(move |fake: &hands::fake::Fake, permit: hands::Permit, until| {
            let shows = comes && matches!(permit.action(), Action::Front);
            let done = fake.act(permit, until);
            fake.world().apps[0].widgets[2].hidden &= !shows;
            done
        });
        desk.engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
        let out = desk.does(&[PASTE]);
        let file = comes && holds == Holds::Files;
        assert_eq!((asked(&desk), desk.record().is_empty()), (file, file), "{comes} {holds:?}: {}", out.text);
    }
}
