//! An app that answers late: no step runs on a window that is about to change, and nothing that it takes back is called
//! done.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::time::Duration;

use common::Desk;
use hands::Role;
use hands::fake::{Does, FakeApp, Manner, w};
use serde_json::json;

/// Whether the note still says what was typed after a click that empties it so many milliseconds later, and whether the
/// receipts said that it does.
fn typed(manner: Manner, ms: u64, beside: &[Does]) -> (bool, bool) {
    let new = Does::Later(ms, Box::new(Does::Clear(2)));
    let mut news = w(Role::Text, "News");
    news.hidden = true;
    let mut page = w(Role::Text, "Page").at("https://example.com/");
    page.hidden = true;
    let widgets = vec![
        w(Role::Window, "Notes"),
        w(Role::Field, "Note").holds("Old"),
        w(Role::Button, "Refresh").does(vec![new]),
        w(Role::Text, "12:04:31"),
        news,
        page,
    ];
    let mut app = FakeApp::new(1, "Notes", widgets);
    app.manner = manner;
    let desk = Desk::new(vec![app]);
    beside.iter().for_each(|does| desk.fake.world().by_itself(1, Duration::ZERO, does.clone()));
    let steps =
        json!([{"do": "click", "target": "Refresh"}, {"do": "type", "target": "Note", "text": "New"}]);
    let out = desk.act("Notes", &steps);
    desk.fake.pass(Duration::from_secs(2));
    let holds = desk.fake.world().apps[0].widgets[1].control.value == "New";
    (holds, !out.text.contains("FAILED"))
}

#[test]
fn a_step_waits_for_what_the_one_before_brings() {
    for manner in [Manner::Handled, Manner::Promised, Manner::Quiet] {
        for ms in [0, 50, 200, 700, 900] {
            assert_eq!(typed(manner, ms, &[]), (true, true), "{manner:?}, {ms} ms");
        }
    }
}

/// What an app does by itself is no answer to a step: a clock that goes on, or a page that only now can be read.
#[test]
fn what_changes_by_itself_is_no_answer() {
    let later = |ms, does| Does::Later(ms, Box::new(does));
    let clock: Vec<Does> =
        (0..20).map(|n| later(15 + n * 60, Does::Say(4, format!("12:04:{}", 32 + n)))).collect();
    let loads = vec![Does::Load(40), later(40, Does::Show(5, true))];
    let page = vec![later(40, Does::Show(6, true))];
    for (what, beside) in [("a clock", clock), ("a page that was loading", loads), ("a page", page)] {
        for manner in [Manner::Handled, Manner::Promised, Manner::Quiet] {
            for ms in [50, 200, 700, 900] {
                assert_eq!(typed(manner, ms, &beside), (true, true), "{what}, {manner:?}, {ms} ms");
            }
        }
    }
}

/// Nothing about the field can change any more, so waiting for it would only take a second.
#[test]
fn what_was_so_already_is_not_waited_for() {
    let mut field = w(Role::Field, "Version").holds("1.2");
    field.echoes = true;
    let desk = Desk::new(vec![FakeApp::new(1, "Notes", vec![w(Role::Window, "Notes"), field])]);
    let out = desk.does(&[("type", "Version", "1.2")]);
    assert!(out.text.contains("SENT, NOT CONFIRMED"), "{}", out.text);
    let took = desk.fake.world().now.0;
    assert!(took < Duration::from_millis(400), "{took:?}");
}

/// A list beside the record it opens: the row is chosen at once, and the fields are the last record's for a while.
#[test]
fn a_field_isnt_filled_before_the_row_clicked_has_opened() {
    for role in [Role::Row, Role::Tab] {
        for ms in [0, 50, 200, 700, 900] {
            let opens = Does::Later(ms, Box::new(Does::Clear(2)));
            let mut app = FakeApp::new(
                1,
                "People",
                vec![
                    w(Role::Window, "People"),
                    w(Role::Field, "Phone").holds("555"),
                    w(role, "Ana").does(vec![opens]),
                ],
            );
            app.manner = Manner::Handled;
            let desk = Desk::new(vec![app]);
            desk.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
            let out = desk.does(&[("click", "Ana", ""), ("type", "Phone", "777")]);
            desk.fake.pass(Duration::from_secs(2));
            let holds = desk.fake.world().apps[0].widgets[1].control.value.clone();
            assert_eq!(holds, "777", "{role:?} {ms}: {}", out.text);
        }
    }
}
