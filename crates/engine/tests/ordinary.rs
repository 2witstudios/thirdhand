//! What an ordinary form costs, on a website that is known and in an app: so many reads, and so long. The fake desktop
//! counts both the same each time, so a wait or a read more is seen here, and not first on somebody's computer.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::{Desk, SITE, confirmed};
use hands::fake::{Does, FakeApp, Manner, Widget, w};
use hands::{Kind, Role};

/// A form of two pages in an app that takes `lag` milliseconds for each thing it is told. On a website, or its own.
fn form(web: bool, manner: Manner, lag: u64) -> Desk {
    let page = |widget: Widget| if web { widget.at(&format!("https://{SITE}/new")) } else { widget };
    let saved = vec![Does::Say(11, "Customer created".into())];
    let mut widgets =
        vec![w(Role::Window, "New customer"), w(Role::Field, "Address").holds("example.com/new")];
    widgets.extend(
        [
            w(Role::Page, "New customer"),
            w(Role::Field, "Full name").on(0),
            w(Role::Field, "Email").on(0),
            w(Role::Popup, "Plan").on(0).offers(&["Free", "Team", "Enterprise"]),
            w(Role::Checkbox, "Newsletter").on(0),
            w(Role::Button, "Continue").on(0).does(vec![Does::Page(1)]),
            w(Role::Field, "Note").on(1),
            w(Role::Button, "Create customer").on(1).does(saved),
            w(Role::Text, "").on(1),
        ]
        .map(page),
    );
    let mut app = FakeApp::new(1, "App", widgets);
    app.app.kind = if web { Kind::Browser } else { app.app.kind };
    (app.manner, app.lag) = (manner, lag);
    let desk = Desk::new(vec![app]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

#[test]
fn an_ordinary_form_costs_no_more_than_it_did() {
    let steps = [
        ("type", "Full name", "Ana"),
        ("type", "Email", "ana@example.com"),
        ("choose", "Plan", "Team"),
        ("click", "Newsletter", ""),
        ("click", "Continue", ""),
        ("type", "Note", "New"),
        ("click", "Create customer", ""),
    ];
    // Of each step alone: its reads and milliseconds, in an app that is quick and in one that takes 30 ms.
    let alone = [
        (&steps[..1], [(7, 34), (7, 64)]),
        (&steps[2..3], [(14, 220), (16, 340)]),
        (&steps[3..4], [(9, 35), (9, 65)]),
        (&steps[4..5], [(9, 35), (9, 65)]),
        (&[("click", "Plan", "")][..], [(9, 36), (9, 96)]),
        (&steps[..], [(49, 273), (55, 572)]),
    ];
    for web in [false, true] {
        for manner in [Manner::Handled, Manner::Promised] {
            for (steps, costs) in alone {
                for (lag, (reads, ms)) in [0, 30].into_iter().zip(costs) {
                    let desk = form(web, manner, lag);
                    let out = desk.does(steps);
                    assert_eq!(confirmed(&out), steps.len(), "{}", out.text);
                    let world = desk.fake.world();
                    let took = (world.reads, world.now.0.as_millis());
                    let what = format!("{steps:?}, web: {web}, {manner:?}, {lag} ms");
                    assert!(took.0 <= reads && took.1 <= ms, "{what}: {took:?} for {:?}", (reads, ms));
                }
            }
        }
    }
}
