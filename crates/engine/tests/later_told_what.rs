//! Which sentences in a dialog only say what is to be chosen there, so that the choice still waits for its button, and
//! that a row of a list waits like a box does.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::Desk;
use common::dialog::{CREATE, PHONE, asked, dialog, inside_it, once, page, site, with};
use common::{allows, form::Step};
use engine::risk::Risk;
use engine::rules::{Answer, Rule, What};
use hands::Role;
use hands::fake::{Does, Widget, w};

fn says(text: &str) -> Desk {
    with(vec![inside_it(w(Role::Text, "").holds(text))])
}

/// What only asks for the choice, or what somebody's details are for.
const ASKS: [&str; 12] = [
    "Choose limited or full access",
    "Choose limited or full access.",
    "Select the type of access",
    "Pick an access level",
    "Choose full or read-only access",
    "How is Email Address used?",
    "Is Email Address linked to the user’s identity?",
    "Is Email Address used for tracking?",
    "Is Email Address used for tracking? No",
    "Are your email address used for tracking?",
    "How is the e-mail address collected?",
    "Choose limited or full access. How is Email Address used?",
];

/// These warn of something, or could.
const WARNS: [&str; 37] = [
    "Is Email Address used by third parties?",
    "Is Email Address used by our partners?",
    "Is Email Address used for our advertisers?",
    "Is Email Address linked with your name?",
    "Choose who gets access",
    "Select people who can access this folder",
    "Select Full access to let this app read your messages",
    "Pick a role to give access",
    "Choose an option to share your location",
    "Your email address will be visible to all members",
    "People can find you by your phone number and email it",
    "Should everyone see your email address?",
    "Email address changes to all customers",
    "Choose limited or full access. Members are told by email.",
    "Choose limited or full access for everyone",
    "Enter limited or full access to it",
    "Choose read or only access to this",
    "Is Email Address used to email customers?",
    "Is Email Address used by everyone here?",
    "Is Email Address used where members can be found?",
    "Is Email Address used for tracking, for $5?",
    "Is Email Address used for tracking.",
    "Is Email used for tracking here?",
    "Choose limited or full access. They hear of it by post.",
    "Who is Email Address used for?",
    "Is Email Address given to others?",
    "How is Email Address usedfor tracking?",
    "Is Email Address used to delete it?",
    "Is Email Address used to buy more?",
    "Is Email Address used to sign you in?",
    "Is Email Address used when it is erased?",
    "Give limited or full access.",
    "This takes effect at once.",
    "Takes effect when you choose it",
    "Once you select, it is there",
    "Full access as soon as chosen",
    "Choose limited or full access. It takes effect today.",
];

#[test]
fn a_sentence_that_only_asks_lets_a_choice_wait() {
    for text in ASKS {
        let desk = says(text);
        assert_eq!(asked(&desk, &[PHONE]), [], "{text}");
        once(&asked(&desk, &[CREATE]), "Create", "until now: “Phone” on");
    }
}

#[test]
fn any_other_is_asked_about_at_once() {
    let waits = |text: &&str| asked(&says(text), &[PHONE]).is_empty();
    let waits: Vec<&str> = WARNS.into_iter().filter(waits).collect();
    assert!(waits.is_empty(), "{waits:#?}");
}

/// Something there couldn't be read, so nobody knows whether that is all it says.
#[test]
fn only_where_all_of_it_was_read() {
    let more = [ASKS[0], "\u{200b}"].map(|text| inside_it(w(Role::Text, "").holds(text)));
    once(&asked(&with(more.into()), &[PHONE]), "Phone", "turn on");
    let row = list(Role::Row, &["Plum", "Pear"]);
    row.fake.world().apps[0].cut = true;
    once(&asked(&row, &[click("Plum")]), "Plum", "");
}

/// Somebody who is told of it, or sees it, is named beside such a sentence.
#[test]
fn nor_beside_one_that_names_others() {
    let more = [ASKS[0], "Members are told by email."].map(|text| inside_it(w(Role::Text, "").holds(text)));
    once(&asked(&with(more.into()), &[PHONE]), "Phone", "turn on");
}

/// The practice copy's own words, on the choices themselves.
#[test]
fn the_buttons_question_has_the_choice_and_its_kind() {
    let name = "Is Email Address linked to the user’s identity? Yes";
    let desk = with(vec![inside_it(w(Role::Radio, name))]);
    let step = ("click", name, "");
    assert_eq!(asked(&desk, &[step]), []);
    once(&asked(&desk, &[CREATE]), name, "which may send something");
    let mut desk = with(vec![inside_it(w(Role::Radio, name))]);
    let never = Rule { answer: Answer::Never, ..allows("own", Some(What::Send), site()) };
    desk.caller.layers[0].rules.push(never);
    let out = desk.does(&[step]);
    assert!(out.failed && out.text.contains("never"), "{}", out.text);
}

/// A dialog with these in a list, as rows or as options.
fn list(role: Role, names: &[&str]) -> Desk {
    let rows: Vec<Widget> = names.iter().map(|name| inside_it(w(role, name))).collect();
    let mut all = dialog();
    all.splice(1..5, []);
    all.extend([vec![inside_it(w(Role::Text, "").holds("Below it"))], rows].concat());
    page(all)
}

fn click(name: &'static str) -> Step {
    ("click", name, "")
}

#[test]
fn a_row_waits_for_the_button() {
    for role in [Role::Row, Role::Option] {
        let desk = list(role, &["Plum", "Pear"]);
        assert_eq!(asked(&desk, &[click("Plum")]), [], "{role:?}");
        once(&asked(&desk, &[CREATE]), "Create", "“Plum”");
        // A deed, a price and an answer aren't left to the button.
        for name in ["Delete it", "Plum for $5", "Yes", "ja", "No"] {
            let all = asked(&list(role, &[name, "Pear"]), &[click(name)]);
            assert!(all.len() == 1, "{role:?} {name}: {all:?}");
        }
        // Nor where no dialog has one.
        let flat = page(vec![w(role, "Plum"), w(role, "Pear"), w(Role::Button, "Save")]);
        once(&asked(&flat, &[click("Plum")]), "Plum", "");
    }
}

/// The one chosen last is what the button is asked about, if the list shows that.
#[test]
fn another_row_takes_its_place() {
    let desk = list(Role::Row, &["Plum", "Pear"]);
    assert_eq!(asked(&desk, &[click("Plum"), click("Pear")]), []);
    let all = asked(&desk, &[CREATE]);
    once(&all, "Create", "until now: “Pear”. ");
}

/// "ja" is Japanese beside "fr-FR", and a yes beside "nein" or "no".
#[test]
fn a_language_is_no_yes() {
    for role in [Role::Row, Role::Option] {
        let desk = list(role, &["it", "ja", "fr-FR"]);
        assert_eq!(asked(&desk, &[click("ja")]), [], "{role:?}");
        once(&asked(&desk, &[CREATE]), "Create", "“ja”");
        for others in [vec!["ja", "nein"], vec!["ja", "no"], vec!["ja", "fr-FR", "Not now"], vec!["ja"]] {
            let all = asked(&list(role, &others), &[click("ja")]);
            assert!(all.len() == 1, "{role:?} {others:?}: {all:?}");
        }
        // Where nothing waits for a button it is asked about like any other.
        let flat = page(["ja", "fr-FR"].map(|name| w(role, name)).into());
        assert_eq!(asked(&flat, &[click("ja")])[0].0, Risk::Unclear, "{role:?}");
        let cut = list(role, &["ja", "fr-FR"]);
        cut.fake.world().apps[0].cut = true;
        assert_eq!(asked(&cut, &[click("ja")]).len(), 1, "{role:?}");
    }
}

/// A page draws only the rows that are in sight. One that is gone from there has answered nothing.
#[test]
fn a_row_that_is_no_longer_drawn_ends_nothing() {
    let desk = list(Role::Row, &["it", "ja", "fr-FR"]);
    let gone = [7, 8].map(|id| Does::Show(id, false));
    desk.fake.world().apps[0].nth(8).unwrap().does = gone.into();
    assert_eq!(asked(&desk, &[click("it"), click("ja")]), []);
    once(&asked(&desk, &[CREATE]), "Create", "“it”");
}

/// What a form says is missing in it is about no row of a list, nor of one whose rows are told as options.
#[test]
fn a_form_that_says_what_is_missing_asks_for_no_row() {
    for role in [Role::Row, Role::Option] {
        let missing = ["Enter a SKU", "Choose limited or full access"];
        let texts = missing.map(|text| inside_it(w(Role::Text, "").holds(text)));
        let rows = ["de-DE", "ja"].map(|name| inside_it(w(role, name)));
        let desk = with([texts, rows].concat());
        assert_eq!(asked(&desk, &[click("de-DE"), click("ja")]), [], "{role:?}");
        // The second took the place of the first.
        once(&asked(&desk, &[CREATE]), "Create", "until now: “ja”, which");
    }
}

/// "Only me" is chosen in a list that a page draws itself, and "Team" is clicked: that can be done at once.
fn people(name: &'static str, role: Role) -> Vec<Widget> {
    let mut all = ["Only me", name].map(|name| w(role, name));
    all[0].control.selected = true;
    all.into()
}

/// That its list shows which one is chosen says nothing of what an option does.
#[test]
fn an_option_outside_of_a_dialog_is_asked_about() {
    let all = asked(&page(people("Team", Role::Option)), &[click("Team")]);
    assert!(matches!(&all[..], [(Risk::Unclear, _)]), "{all:?}");
}

/// In a dialog that is committed later it waits for that, and is named then.
#[test]
fn an_option_in_a_dialog_waits_and_is_named() {
    let desk = with(people("Team", Role::Option).into_iter().map(inside_it).collect());
    assert_eq!(asked(&desk, &[click("Team")]), []);
    once(&asked(&desk, &[CREATE]), "Create", "until now: “Team”");
}

/// What stands around it counts for an option as for a button, on the page and in a dialog that warns.
#[test]
fn an_option_under_a_warning_is_asked_about_for_that() {
    for inside in [false, true] {
        let desk = || {
            let all =
                [vec![w(Role::Text, "").holds("This deletes all messages.")], people("7 days", Role::Option)];
            if inside { with(all.concat().into_iter().map(inside_it).collect()) } else { page(all.concat()) }
        };
        let all = asked(&desk(), &[click("7 days")]);
        assert!(matches!(&all[..], [(Risk::Delete, _)]), "{inside}: {all:?}");
        let mut strict = desk();
        let never = Rule { answer: Answer::Never, ..allows("own", Some(What::Delete), site()) };
        strict.caller.layers[0].rules.push(never);
        let out = strict.does(&[click("7 days")]);
        assert!(out.failed && out.text.contains("REFUSED"), "{inside}: {}", out.text);
    }
}

/// An option of a risky name is asked about at once, as such a row is. What a menu holds never passes for either: it is
/// done at once, whatever is chosen beside it and wherever it stands.
#[test]
fn a_risky_option_is_asked_about_and_a_menu_item_is_none() {
    let risky = ["Delete account", "Make public", "Public", "Send to everyone", "Buy for $5", "Yes"];
    let long = "Put all of this in front of everybody";
    for inside in [false, true] {
        let asks = |role, name| {
            let all = people(name, role);
            let desk = if inside { with(all.into_iter().map(inside_it).collect()) } else { page(all) };
            asked(&desk, &[click(name)])
        };
        for name in risky {
            let (row, option) = (asks(Role::Row, name), asks(Role::Option, name));
            // A row that only shows something else runs in its list too.
            assert!(option.len() == 1 && row.len() == 1, "{name}: {option:?} {row:?}");
            assert!(option[0].0 == row[0].0, "{name}, {inside}: {option:?} {row:?}");
        }
        for name in risky.into_iter().chain(["Team"]) {
            assert_eq!(asks(Role::MenuItem, name).len(), 1, "{name}, {inside}");
        }
        assert_eq!(asks(Role::Option, long).len(), usize::from(!inside));
    }
    // However long it is, it is a choice and no content.
    let desk = with(people(long, Role::Option).into_iter().map(inside_it).collect());
    once(&asked(&desk, &[click(long), CREATE]), "Create", &format!("until now: “{long}”"));
}

/// An answer among the options is asked about with what it answers.
#[test]
fn an_option_that_answers_is_asked_about_with_its_question() {
    let mut all = people("Yes", Role::Option);
    all.push(w(Role::Text, "").holds("Do you agree to the terms?"));
    let desk = with(all.into_iter().map(inside_it).collect());
    once(&asked(&desk, &[click("Yes")]), "Yes", "“Do you agree to the terms?”");
}

/// A row that is called like a button and goes with what was asked about ends nothing: it only chooses.
#[test]
fn a_row_that_is_called_like_a_button_ends_nothing() {
    let goes = [3, 4].map(|id| Does::Show(id, false)).into();
    let all = vec![w(Role::Radio, "Make public"), w(Role::Row, "Create").does(goes), w(Role::Button, "Save")];
    let desk = page(all);
    assert_eq!(asked(&desk, &[click("Make public")])[0].0, Risk::Publish);
    asked(&desk, &[click("Create")]);
    let all = asked(&desk, &[click("Save")]);
    assert!(matches!(&all[..], [(Risk::Publish, _)]), "{all:?}");
}
