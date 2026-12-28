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
        once(&asked(&desk, &[CREATE]), "Create", "“de-DE”, “ja”");
    }
}

/// It runs by itself only where its list shows which one is chosen. A long one is no content, as a row's words are.
#[test]
fn an_option_of_an_open_list_is_a_row() {
    let long = "Put all of this in front of everybody";
    let desk = || page(["Plum", "Pear", long].map(|name| w(Role::Option, name)).into());
    let [(Risk::Unclear, what)] = &asked(&desk(), &[click("Plum")])[..] else { panic!("one question") };
    assert!(what.contains("“Plum” in a list"), "{what}");
    let shown = desk();
    shown.fake.world().apps[0].nth(4).unwrap().control.selected = true;
    assert_eq!(asked(&shown, &[click("Plum")]), []);
    assert_eq!(asked(&desk(), &[click(long)]).len(), 1);
}
