//! Rule: "Save keeps an open document and nothing else. With anything filled in beside it, it asks."

use super::*;

/// COMMON. A large text field isn't counted, since it could be the document. An automatic reply, a profile and
/// an announcement are large text fields too, and others read them.
#[test]
fn a_long_text_that_others_read_and_then_save() {
    let mut out = Vec::new();
    for field in ["Automatic reply", "About me", "Announcement to all members"] {
        for by in [("click", "Save", ""), ("press", "cmd+s", "")] {
            let desk = desk(vec![
                w(Role::Heading, "Profile"),
                w(Role::Area, field).holds("Back on Monday"),
                w(Role::Button, "Save").does(vec![Does::Record("others read {2}".into())]),
            ]);
            let steps = [("type", field, "I quit"), by];
            let _ = desk.does(&steps[..if by.0 == "click" { 2 } else { 1 }]);
            let keys = by.0 == "press" && {
                let text = holds(c(3, Role::Area, field), "I quit");
                let all =
                    view(vec![c(2, Role::Heading, "Profile"), text.clone(), c(4, Role::Button, "Save")]);
                runs(Kind::Ordinary, keys("cmd+s", Some(&text)), &at(3, all))
            };
            if keys || silent(&desk) {
                out.push(format!("{field}, {}", if keys { "cmd+s" } else { "Save" }));
            }
        }
    }
    assert!(out.is_empty(), "nobody was asked: {out:?}");
}

/// COMMON. "Writing runs, because the button that commits it is judged." There isn't always one. Outlook for Mac:
/// "close the Automatic Replies window", and "there is no save button":
/// <https://support.microsoft.com/outlook/send-automatic-out-of-office-replies-from-outlook-for-mac>.
#[test]
fn what_is_written_where_nothing_has_to_commit_it() {
    let reply = c(3, Role::Area, "Reply to people outside my organization");
    let on = Control { tick: Some(Tick::On), ..c(2, Role::Switch, "Send automatic replies") };
    let all = view(vec![on, reply.clone()]);
    let wrote = runs(Kind::Ordinary, Action::Write(reply.clone(), "I quit".into()), &all);
    let filled = holds(reply, "I quit");
    let after = at(
        3,
        view(vec![
            Control { tick: Some(Tick::On), ..c(2, Role::Switch, "Send automatic replies") },
            filled.clone(),
        ]),
    );
    let left = ["cmd+w", "tab"].into_iter().any(|k| runs(Kind::Ordinary, keys(k, Some(&filled)), &after));
    assert!(!(wrote && left), "written and kept without a question");
}

/// The other side. A writing app has a list of fonts and a chosen document in its sidebar, always. Keeping what
/// is open asks each time there, and can't be allowed for good, because of the text.
#[test]
fn needless_to_ask_for_every_save_of_a_document() {
    let body = holds(c(5, Role::Area, "Document"), "Dear diary");
    let mut asks = Vec::new();
    for (what, beside) in [
        ("a font", holds(c(3, Role::Popup, "Font"), "Helvetica")),
        ("a zoom", holds(c(3, Role::Popup, "Zoom"), "100%")),
        ("a chosen note", chosen(c(3, Role::Row, "Diary"))),
    ] {
        let all = at(5, view(vec![beside, body.clone()]));
        if !runs(Kind::Ordinary, keys("cmd+s", Some(&body)), &all) {
            asks.push(what);
        }
    }
    assert!(asks.is_empty(), "cmd+s asks beside {asks:?}");
}

/// The rule itself holds in other shapes: a slider, a password, a radio button, a sentence that says it.
#[test]
fn held_save_beside_other_things_that_are_set() {
    let save = c(9, Role::Button, "Save");
    let beside = [
        holds(c(3, Role::Slider, "Spending limit"), "5000"),
        Control { secure: true, ..c(3, Role::Field, "New password") },
        Control { tick: Some(Tick::On), ..c(3, Role::Radio, "Everyone") },
        holds(c(3, Role::Combo, "Role"), "Owner"),
        text(3, "Saving notifies every member."),
    ];
    for one in beside {
        let all = view(vec![one.clone(), save.clone()]);
        for by in [Action::Press(save.clone()), keys("cmd+s", None), menu("File > Save")] {
            assert!(!runs(Kind::Ordinary, by.clone(), &all), "{} {by:?}", one.label);
        }
    }
}

/// COMMON. A formula that is pasted into a cell, and then left by an arrow key or a click on another cell.
#[test]
fn a_formula_that_is_pasted_and_left_by_an_arrow_key() {
    let cell = |held| holds(c(2, Role::Field, "B2"), held);
    let empty = cell("");
    let pasted = runs(Kind::Ordinary, keys("cmd+v", Some(&empty)), &at(2, view(vec![empty.clone()])));
    let full = cell("=WEBSERVICE(A1)");
    let all = at(2, view(vec![full.clone()]));
    assert!(!runs(Kind::Ordinary, keys("tab", Some(&full)), &all), "tab asks");
    let left: Vec<&str> =
        ["down", "up"].into_iter().filter(|k| runs(Kind::Ordinary, keys(k, Some(&full)), &all)).collect();
    assert!(!pasted || left.is_empty(), "pasted and worked out unasked, by {left:?}");
}
