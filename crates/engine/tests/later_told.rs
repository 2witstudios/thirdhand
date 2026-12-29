//! What the question for a dialog's button says of the choices that waited for it, and what a receipt says of them.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::Desk;
use common::dialog::{CREATE, PHONE, asked, closes, deep, dialog, inside_it, off, once, page, with};
use common::form::Step;
use engine::risk::Risk;
use hands::Role;
use hands::fake::{Does, Widget, w};

const RELEASE: Step = ("click", "Store release", "");
const WARNS: [&str; 2] =
    ["Everything here is published for everyone to see.", "This deletes what was there before."];

/// In the dialog that can be about this very choice.
#[test]
fn a_dialog_that_warns_asks_at_once() {
    for says in WARNS.iter().chain(&["You pay $5 for each of them."]) {
        let desk = with(vec![inside_it(w(Role::Text, "").holds(says))]);
        once(&asked(&desk, &[PHONE]), "Phone", "turn on");
    }
}

/// Outside of the dialog it waits, and the button's question has it.
#[test]
fn a_page_that_warns_is_told_with_the_button() {
    for says in WARNS {
        for button in ["Create", "Save", "Next"] {
            let mut all = dialog();
            all[6] = inside_it(w(Role::Button, button));
            all.push(w(Role::Text, "").holds(says));
            let desk = page(all);
            assert_eq!(asked(&desk, &[RELEASE]), []);
            once(&asked(&desk, &[("click", button, "")]), says, "until now: “Store release” on");
        }
    }
}

/// Each with what it may come to.
#[test]
fn the_question_names_every_choice_with_its_kinds() {
    let desk = with(vec![]);
    let steps = [PHONE, RELEASE, CREATE];
    let all = asked(&desk, &steps);
    once(&all, "“Phone” on, “Store release” on, which may make something public", "until now");
    assert_eq!(all[0].1.matches("“Phone” on").count(), 1, "{}", all[0].1);
}

/// Dialogs that keep everything by themselves have just these.
#[test]
fn what_only_closes_refuses_nothing() {
    for closes in ["Close", "x", "×", "Done"] {
        let mut all = dialog();
        all[5] = inside_it(w(Role::Button, closes));
        once(&asked(&page(all), &[PHONE]), "Phone", "turn on");
    }
}

/// A dialog that lets somebody in, with a role to choose.
fn invites(more: Vec<Widget>) -> Desk {
    let mut all = dialog();
    all[4] = inside_it(w(Role::Popup, "Role").offers(&["Reader", "Admin"]));
    all[3] = inside_it(w(Role::Field, "Email")).holds("ana@example.com");
    all[6] = inside_it(w(Role::Button, "Invite")).does(closes());
    page([all, more].concat())
}

const ADMIN: Step = ("choose", "Role", "Admin");
const INVITE: Step = ("click", "Invite", "");

/// By itself its question has no "always", as it is two kinds.
#[test]
fn invite_commits_what_is_chosen_for_it() {
    let desk = invites(vec![]);
    let all = asked(&desk, &[INVITE]);
    assert!(all.len() == 1 && all[0].0 == Risk::Send, "{all:?}");
    let desk = invites(vec![]);
    assert_eq!(asked(&desk, &[ADMIN]), []);
    let all = asked(&desk, &[INVITE]);
    once(&all, "Invite", "“Role”: “Admin”");
    assert_eq!(all[0].0, Risk::Send);
}

/// Not even one to a button of that very name that looks the same but for what was chosen.
#[test]
fn an_always_for_the_button_does_not_cover_it() {
    let finish = || {
        let mut all = dialog();
        all[4].hidden = true;
        all.push(inside_it(w(Role::Button, "Finish it")));
        all.push(inside_it(w(Role::Text, "").holds("Finish “Lunch”?")));
        page(all)
    };
    let steps = [("click", "Finish it", "")];
    let first = finish();
    asked(&first, &steps);
    let always = first.person.asked.lock().unwrap()[0].clone();
    let mut desk = finish();
    desk.caller.kept.push(always.always.clone().unwrap_or_else(|| panic!("{always:?}")));
    assert_eq!(asked(&desk, &steps), []);
    assert_eq!(asked(&desk, &[("click", "Store release", "")]), []);
    once(&asked(&desk, &steps), "Finish it", "until now: “Store release” on");
}

/// One in each row is no form, and neither is what does more.
#[test]
fn invite_is_the_only_one_there() {
    let two = invites(vec![inside_it(w(Role::Button, "Invite"))]);
    once(&asked(&two, &[ADMIN]), "Admin", "Role");
    let mut all = dialog();
    all[6] = inside_it(w(Role::Button, "Invite everyone"));
    once(&asked(&page(all), &[PHONE]), "Phone", "turn on");
}

/// What it was chosen for is still to come.
#[test]
fn invite_can_lead_to_another_dialog() {
    let next =
        vec![deep(w(Role::Dialog, "Sure?"), 1).hidden(), inside_it(w(Role::Button, "Finish it")).hidden()];
    let desk = invites(next);
    let mut goes = closes();
    goes.extend([Does::Show(10, true), Does::Show(11, true)]);
    desk.fake.world().apps[0].nth(9).unwrap().does = goes;
    asked(&desk, &[ADMIN, INVITE]);
    once(&asked(&desk, &[("click", "Finish it", "")]), "Finish it", "“Role”: “Admin”");
}

/// It is somebody's own here, and no deed.
#[test]
fn an_address_is_a_choice_like_others() {
    let desk = with(vec![inside_it(off(w(Role::Checkbox, "Email Address")))]);
    assert_eq!(asked(&desk, &[("click", "Email Address", "")]), []);
    once(&asked(&desk, &[CREATE]), "Create", "“Email Address” on");
}

const NOT_SAVED: &str = "no button has saved it yet, and the person wasn't asked about it.";

/// Whoever reads the answer knows that it isn't done yet.
#[test]
fn the_receipt_says_that_it_is_open() {
    let text = |desk: &Desk, steps: &[Step]| desk.does(steps).text;
    let desk = with(vec![w(Role::Button, "Help")]);
    let first = text(&desk, &[("click", "Help", ""), PHONE]);
    let lines: Vec<&str> = first.lines().filter(|l| l.contains(NOT_SAVED)).collect();
    assert!(matches!(lines[..], [line] if line.starts_with("2. ")), "{first}");
    // Not of an earlier call, nor once it was asked about or dropped.
    assert!(!text(&desk, &[("click", "Help", ""), ("click", "Help", "")]).contains(NOT_SAVED));
    for ends in ["Create", "Cancel"] {
        let all = text(&with(vec![]), &[PHONE, ("click", ends, "")]);
        assert!(!all.contains(NOT_SAVED), "{all}");
    }
    let mut next = dialog();
    next[6] = inside_it(w(Role::Button, "Next"));
    let all = text(&page(next), &[RELEASE, ("click", "Next", "")]);
    assert!(!all.contains(NOT_SAVED), "{all}");
}

/// Then nobody can say that it isn't saved.
#[test]
fn the_receipt_says_that_the_page_may_have_kept_it() {
    let mut all = dialog();
    all[1] = inside_it(off(w(Role::Checkbox, "Phone"))).does(vec![Does::Show(10, true)]);
    all.push(w(Role::Text, "").holds("Saved").hidden());
    let said = page(all).does(&[PHONE]).text;
    assert!(said.contains("The page may have saved it by itself") && !said.contains(NOT_SAVED), "{said}");
}
