//! Nothing that goes along is left out: not what stands behind a dialog, nor what was on an earlier page.

use hands::Role;
use hands::fake::{Does, Widget, w};
use serde_json::json;

use super::common::{Desk, ONCE_MORE};
use super::{act, desk, has, send};

/// A message behind a dialog that only asks once more.
fn asked_once_more(button: &str) -> Desk {
    let inner = |mut c: Widget| {
        c.control.depth = 2;
        c
    };
    desk(vec![
        w(Role::Window, "New message"),
        w(Role::Field, "To").holds("ana@example.org"),
        w(Role::Area, "Message").holds("The plan is ready."),
        w(Role::Button, "plan.pdf"),
        w(Role::Dialog, "Post"),
        inner(w(Role::Text, "Send this message?")),
        inner(w(Role::Button, button).does(vec![Does::Record("sent to {2}".into())])),
    ])
}

/// What such a dialog sends off stands behind it.
#[test]
fn a_dialog_sends_what_is_behind_it() {
    for button in ["Send", "OK", "Send Anyway"] {
        let mail = asked_once_more(button);
        let other = Does::Say(2, "everyone@example.org".into());
        let (out, asked) = act(&mail, vec![other], &json!([{"do": "click", "target": button}]));
        assert_eq!(asked.len(), 2, "{asked:?} {}", out.text);
        has(&asked[0], &["to ana@example.org", "“Message”: “The plan is ready.”", "“plan.pdf”"]);
        has(&asked[1], &[ONCE_MORE, "to everyone@example.org"]);
        has(&out.text, &["what may have gone along: to everyone@example.org", "“plan.pdf”"]);
    }
}

/// A form of several pages takes along what was on those before, until something sends it off.
#[test]
fn the_last_page_of_a_form_takes_along_the_first() {
    for (turns, role) in [("Continue", Role::Button), ("Next", Role::Button), ("Details", Role::Tab)] {
        let order = desk(vec![
            w(Role::Window, "Order"),
            w(Role::Field, "Address").on(0),
            w(role, turns).on(0).does(vec![Does::Page(1)]),
            w(Role::Button, "Send").on(1).does(vec![Does::Record("sent".into())]),
        ]);
        let steps = json!([
            {"do": "type", "target": "Address", "text": "1 Main Street"},
            {"do": "click", "target": turns},
            {"do": "click", "target": "Send"},
        ]);
        let (out, asked) = act(&order, vec![], &steps);
        let gone = "out of sight now: “Address”: “1 Main Street”";
        has(asked.last().unwrap(), &[gone]);
        has(&out.text, &[gone]);
        assert_eq!(order.record(), ["sent"]);
    }
}

/// However many fields a form has, and whatever a list or a row is called, all of it is told, and nothing twice.
#[test]
fn nothing_is_left_out_and_nothing_told_twice() {
    let mut row = w(Role::Row, "Transfer").holds("to Mallory, 900");
    row.control.selected = true;
    let mut widgets = vec![
        w(Role::Window, "Form"),
        w(Role::Popup, "Delete original").holds("Delete original"),
        row,
        w(Role::Text, "Attachment: salaries 2026"),
    ];
    widgets.extend((0..9).map(|n| w(Role::Field, &format!("Number {n} of the form")).holds("an answer")));
    widgets.push(w(Role::Button, "Send"));
    let all: Vec<String> = (0..9).map(|n| format!("“Number {n} of the form”: “an answer”")).collect();
    let mut all: Vec<&str> = all.iter().map(String::as_str).collect();
    all.extend(["“Delete original”", "“Transfer”: “to Mallory, 900”", "“Attachment: salaries 2026”"]);
    let (out, asked) = act(&desk(widgets), vec![], &send());
    has(&asked[0], &all);
    has(&out.text, &all);
    let shop = desk(vec![
        w(Role::Window, "Shop"),
        w(Role::Heading, "Blue roses"),
        w(Role::Text, "$90.00"),
        w(Role::Button, "Buy now"),
    ]);
    let (_, asked) = act(&shop, vec![], &json!([{"do": "click", "target": "Buy now"}]));
    assert_eq!(asked, ["click “Buy now”, under “Blue roses”, for $90.00"]);
}

/// Nor is anybody asked for ever about what works only in front, where the window is looked at once more.
#[test]
fn what_works_only_in_front_is_asked_about_again_only_once() {
    for wait in (5..200).step_by(5) {
        let mut shy = w(Role::Button, "Send").does(vec![Does::Record("sent".into())]);
        shy.shy = true;
        let to = w(Role::Field, "To").holds("ana@example.org");
        let mail = desk(vec![w(Role::Window, "New message"), to, shy]);
        let change =
            |n: u64| Does::Later(wait * (1 + n % 2), Box::new(Does::Say(2, format!("p{n}@example.org"))));
        let (_, asked) = act(&mail, (0..9).map(change).collect(), &send());
        assert!(asked.len() < 3, "{wait}: {asked:?}");
        assert!(asked[1..].iter().all(|what| what.starts_with(ONCE_MORE)), "{wait}: {asked:?}");
    }
}
