//! An app that answers late: no step runs on a window that is about to change, and nothing that it takes back is called
//! done.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::Desk;
use hands::Role;
use hands::fake::{Does, FakeApp, Manner, w};
use serde_json::json;

/// Whether the note still says what was typed after a click that empties it so many milliseconds later, and whether the
/// receipts said that it does.
fn typed(manner: Manner, ms: u64) -> (bool, bool) {
    let new = Does::Later(ms, Box::new(Does::Clear(2)));
    let widgets = vec![
        w(Role::Window, "Notes"),
        w(Role::Field, "Note").holds("Old"),
        w(Role::Button, "Refresh").does(vec![new]),
    ];
    let mut app = FakeApp::new(1, "Notes", widgets);
    app.manner = manner;
    let desk = Desk::new(vec![app]);
    let steps =
        json!([{"do": "click", "target": "Refresh"}, {"do": "type", "target": "Note", "text": "New"}]);
    let out = desk.act("Notes", &steps);
    desk.fake.pass(std::time::Duration::from_secs(2));
    let holds = desk.fake.world().apps[0].widgets[1].control.value == "New";
    (holds, !out.text.contains("FAILED"))
}

#[test]
fn a_step_waits_for_what_the_one_before_brings() {
    for manner in [Manner::Handled, Manner::Promised, Manner::Quiet] {
        for ms in [0, 50, 200, 700, 900] {
            assert_eq!(typed(manner, ms), (true, true), "{manner:?}, {ms} ms");
        }
    }
}
