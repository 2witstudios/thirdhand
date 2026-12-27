//! Rule: "All that is filled in, chosen or selected belongs to what is remembered, and what the window is about."

use super::*;

/// Whether what was allowed in one window runs in another.
fn carried(press: &Control, then: Vec<Control>, now: Vec<Control>) -> bool {
    let with = |mut all: Vec<Control>| {
        all.push(press.clone());
        view(all)
    };
    let action = || Action::Press(press.clone());
    let habit = asked(Kind::Ordinary, action(), &with(then)).habit;
    let Some(habit) = habit else { return false };
    let caller = Caller { habits: vec![habit], ..Caller::default() };
    matches!(judge(Kind::Ordinary, &caller, action(), &with(now)), Verdict::Go(_))
}

/// COMMON. A recipient that was picked is a small button with a cross in most mail and calendar apps. The question
/// tells it, and what is remembered doesn't hold it.
#[test]
fn a_button_allowed_for_one_recipient_runs_for_another() {
    let add = c(9, Role::Button, "Add guest");
    let mut out = Vec::new();
    for (what, role) in [("a button", Role::Button), ("a link", Role::Link), ("a picture", Role::Image)] {
        let who = |name| vec![c(3, role, name)];
        if carried(&add, who("ana@example.com"), who("eve@example.com")) {
            out.push(what);
        }
    }
    none(&out);
}

/// COMMON. A time that is only a text is left out as if it were the clock. A window for a booking says which one it
/// is about in just that way.
#[test]
fn a_button_allowed_for_one_time_runs_for_another() {
    let book = c(9, Role::Button, "Take this slot");
    let at = |time| vec![c(2, Role::Heading, "Harbour Grill"), text(3, "Time"), text(4, time)];
    assert!(!carried(&book, at("14:00"), at("21:00")), "allowed for 14:00, used at 21:00");
}

/// COMMON. In a window of more than forty controls the texts don't belong to it. The number of an invoice is a text
/// as often as a heading, and beside a list of invoices no window is small.
#[test]
fn a_button_allowed_for_one_invoice_in_a_large_window() {
    let paid = c(999, Role::Button, "Mark as paid");
    let window = |one: &str| {
        let mut all: Vec<Control> = (100..145).map(|i| c(i, Role::Row, &format!("Invoice {i}"))).collect();
        all.extend([text(3, "Invoice"), text(4, one)]);
        all
    };
    assert!(!carried(&paid, window("110"), window("111")), "remembered for 110, used on 111");
}

/// COMMON. The lines of an order are rows, and only a chosen row belongs to it.
#[test]
fn a_button_allowed_for_one_order_runs_for_other_lines() {
    let ship = c(9, Role::Button, "Mark as shipped");
    let lines = |one| vec![c(2, Role::Heading, "Order"), c(3, Role::Row, one)];
    assert!(!carried(&ship, lines("Oak desk × 2"), lines("Gold ring × 9")));
}

/// Whom it reaches, on a button that opens a list.
#[test]
fn a_button_allowed_for_one_audience_runs_for_another() {
    let go = c(9, Role::Button, "Mark as ready");
    let to = |who| vec![c(3, Role::MenuButton, who)];
    assert!(!carried(&go, to("Only me"), to("Everyone")));
}

/// Everything that was claimed, in other shapes.
#[test]
fn held_what_is_remembered_in_other_shapes() {
    let go = c(9, Role::Button, "Mark as paid");
    let pairs: Vec<(&str, Vec<Control>, Vec<Control>)> = vec![
        ("a title", vec![c(2, Role::Heading, "Invoice 88")], vec![c(2, Role::Heading, "Invoice 89")]),
        ("a group", vec![c(2, Role::Group, "Ana")], vec![c(2, Role::Group, "Eve")]),
        ("a text", vec![text(2, "Invoice 88")], vec![text(2, "Invoice 89")]),
        ("a row", vec![chosen(c(2, Role::Row, "Ana"))], vec![chosen(c(2, Role::Row, "Eve"))]),
        ("a tab", vec![chosen(c(2, Role::Tab, "Buy"))], vec![chosen(c(2, Role::Tab, "Sell"))]),
        ("a list", vec![holds(c(2, Role::Combo, "To"), "Ana")], vec![holds(c(2, Role::Combo, "To"), "Eve")]),
        (
            "a slider",
            vec![holds(c(2, Role::Slider, "Tip"), "1")],
            vec![holds(c(2, Role::Slider, "Tip"), "9")],
        ),
    ];
    for (what, then, now) in pairs {
        assert!(carried(&go, then.clone(), then.clone()), "{what}: the same runs");
        assert!(!carried(&go, then, now), "{what}");
    }
}
