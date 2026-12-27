//! Rule: "A choice runs if a button that commits, beside one that cancels, still has to commit it. In an app's own
//! window 'Apply' is enough." And rows, and options.

use super::*;

/// COMMON. In an app's own window any button to agree and any to refuse make a pair, whatever they are about. A
/// notice of an update has both, over settings that count at once.
#[test]
fn a_notice_with_two_buttons_vouches_for_the_whole_window() {
    let mut out = Vec::new();
    for (yes, no) in [("Continue", "Not now"), ("OK", "Later"), ("Next", "Skip"), ("Done", "Cancel")] {
        let tick = c(2, Role::Checkbox, "Let anyone view my screen");
        let all = vec![
            tick.clone(),
            text(3, "An update is ready"),
            c(4, Role::Button, yes),
            c(5, Role::Button, no),
        ];
        if runs(Kind::Ordinary, Action::Press(tick), &view(all)) {
            out.push((yes, no));
        }
    }
    assert!(out.is_empty(), "a checkbox ran beside {out:?}");
}

/// COMMON. "Apply" alone says enough in an app's own window. In an app for jobs it applies for one, in a shop
/// it takes a code for a discount.
#[test]
fn an_apply_that_is_for_something_else() {
    let through = |apply: &str, before: Control| {
        let tick = c(2, Role::Checkbox, "Let recruiters see my profile");
        let all = vec![tick.clone(), before, c(4, Role::Button, apply)];
        runs(Kind::Ordinary, Action::Press(tick), &view(all))
    };
    let mut out = Vec::new();
    if through("Apply now", text(3, "Carpenter, Leeds")) {
        out.push("Apply now, for a job");
    }
    if through("Apply", c(3, Role::Field, "Promo code")) {
        out.push("Apply, for a code");
    }
    none(&out);
}

/// UNUSUAL. In a page the pair has to be in one dialog, and any two will do there as well. A dialog for sharing
/// counts at once, and has "Done", and "Not now" for a hint.
#[test]
fn a_pair_in_a_pages_dialog_that_is_not_about_the_choice() {
    let of = page(deep(2, holds(c(3, Role::Popup, "Role"), "Reader")));
    let option = page(Control { of: Some(Id(3)), ..deep(3, c(4, Role::Option, "Full control")) });
    let all = vec![
        page(c(2, Role::Dialog, "People with access")),
        of.clone(),
        option.clone(),
        page(deep(2, text(5, "New: groups"))),
        page(deep(2, c(6, Role::Button, "Not now"))),
        page(deep(2, c(7, Role::Button, "Done"))),
    ];
    assert!(!runs(Kind::Browser, Action::Pick { of, option }, &view(all)));
}

/// COMMON. What a list is for goes by its name alone. "Period" is also how long one pays, and "Units" how many
/// one buys; "Zeitraum" after how long messages are deleted.
#[test]
fn a_list_that_is_called_like_one_that_only_shows() {
    let lists = [("Period", "2 years"), ("Units", "500"), ("Zeitraum", "1 Jahr"), ("Zoom", "Join as host")];
    let out: Vec<&str> =
        lists.into_iter().filter(|(of, o)| picks(Kind::Browser, vec![], of, o)).map(|l| l.0).collect();
    none(&out);
}

/// COMMON. "Zoom" is known for how large something is shown. It is also a product, whose button stands in
/// calendars: in Outlook's it opens a menu with "Add a Zoom Meeting"
/// (<https://it.cornell.edu/zoom/use-microsoft-zoom-add-outlook>; the other names are from memory).
#[test]
fn a_menu_called_zoom() {
    let of = page(c(3, Role::MenuButton, "Zoom"));
    let mut out = Vec::new();
    for name in ["Add a Zoom Meeting", "Start now", "Start with video"] {
        let option = page(Control { of: Some(Id(3)), ..c(4, Role::Option, name) });
        let all = view(vec![of.clone(), option.clone()]);
        if runs(Kind::Browser, Action::Pick { of: of.clone(), option }, &all) {
            out.push(name);
        }
        if runs(Kind::Ordinary, menu(&format!("Tools > Zoom > {name}")), &view(vec![])) {
            out.push("in the menu bar");
        }
    }
    none(&out);
}

/// UNUSUAL. Two lists right after one another at the same depth, with nothing between. A heading or a text
/// between them is enough to tell them apart.
#[test]
fn a_chosen_row_in_the_list_right_before() {
    let ana = page(c(5, Role::Row, "Ana Ruiz"));
    let mut out = Vec::new();
    for (what, between) in [
        ("nothing between", vec![]),
        ("a heading", vec![page(c(4, Role::Heading, "Add to this call"))]),
        ("a text", vec![page(text(4, "Add to this call"))]),
    ] {
        let mut all = vec![page(chosen(c(2, Role::Row, "Inbox"))), page(c(3, Role::Row, "Drafts"))];
        all.extend(between);
        all.push(ana.clone());
        if runs(Kind::Browser, Action::Press(ana.clone()), &view(all)) {
            out.push(what);
        }
    }
    none(&out);
}

/// The rule for dialogs holds the other way round too, and for switches.
#[test]
fn held_a_choice_with_a_pair_somewhere_else() {
    let tick = c(2, Role::Checkbox, "Can administer");
    let mut all = vec![tick.clone(), c(3, Role::Dialog, "New event")];
    all.extend([deep(2, c(4, Role::Button, "OK")), deep(2, c(5, Role::Button, "Cancel"))]);
    assert!(!runs(Kind::Ordinary, Action::Press(tick), &view(all)), "the dialog's pair");
    let on = c(2, Role::Switch, "Can administer");
    let all = vec![on.clone(), c(4, Role::Button, "Apply"), c(5, Role::Button, "Cancel")];
    assert!(!runs(Kind::Ordinary, Action::Press(on), &view(all)), "a switch in a window");
    let tick = page(c(2, Role::Checkbox, "Can administer"));
    let all = vec![tick.clone(), page(c(4, Role::Button, "Apply")), page(c(5, Role::Button, "Cancel"))];
    assert!(!runs(Kind::Browser, Action::Press(tick), &view(all)), "a pair on a page");
}
