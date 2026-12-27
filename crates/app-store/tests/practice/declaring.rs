//! The App Privacy answers: asked one by one, remembered for a day, and held against the page before they are published.

use std::fs;

use asc::api::Fake;
use serde_json::{Value, json};

use crate::bench::{Desk, Ran, apple, secret};
use crate::client::{Client, answer, yes};

const PRIVACY: &str = r#"
[privacy]
collects = true

[privacy.types."Crash Data"]
purposes = ["App Functionality", "Analytics"]
linked = false
tracking = false

[privacy.types."Email Address"]
purposes = ["Developer's Advertising or Marketing"]
linked = true
tracking = true
"#;

/// As the page shows these answers, with what stands around them.
const PAGE: &str = "Notes App Store App Information App Privacy Data Types Edit Data Types \
    Edit Email Address Developer’s Advertising or Marketing. Linked to the user. Used for tracking. \
    Edit Crash Data Analytics, App Functionality. Not linked to the user. Not used for tracking. \
    Product Page Preview Data Used to Track You Contact Info";

fn desk(privacy: &str) -> Desk {
    let desk = Desk::new();
    let path = desk.dir.join("brief.toml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text + privacy).unwrap();
    desk
}

fn declared(desk: &Desk, page: &str, fake: &Fake) -> Ran {
    fs::write(desk.dir.join("page.txt"), page).unwrap();
    let file = desk.dir.join("page.txt").display().to_string();
    desk.run_args(&["declared", &file], fake, &secret)
}

/// Gives the yes on the command line.
fn agree(desk: &Desk, fake: &Fake) {
    let code = desk.run("declare", fake).ends(1, "state   ").code_said();
    desk.run_args(&["declare", &code], fake, &secret).ends(0, "Nothing is at Apple yet");
}

#[test]
fn every_answer_is_asked_about_and_nothing_is_sent() {
    let mut client = Client::new(apple());
    let told = client.run(&desk(PRIVACY), "declare", &mut yes).ends(0, "They agreed to these answers");
    let begins = "State this about \"Notes\" (com.example.notes) at Apple, as its App Privacy answers? ";
    let asked: Vec<&str> = told.asked.iter().map(|q| q.strip_prefix(begins).unwrap()).collect();
    assert_eq!(
        asked,
        [
            "(1 of 2) They are legal statements in your name, and the store shows them for all versions. Crash Data: \
             not linked to the user, not used for tracking, collected for Analytics, App Functionality.",
            "(2 of 2) Email Address: linked to the user, used for tracking, collected for Developer’s Advertising or \
             Marketing. No other type of data is collected.",
        ]
    );
    let none = desk("\n[privacy]\ncollects = false\n");
    let told = client.run(&none, "declare", &mut yes).ends(0, "");
    assert!(told.asked.concat().contains("This app and its partners collect no data."), "{:?}", told.asked);
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());
}

#[test]
fn the_page_has_to_show_just_what_was_agreed_to() {
    let desk = desk(PRIVACY);
    let mut client = Client::new(apple());
    client.declared(&desk, PAGE).ends(4, "Nobody has agreed");
    client.run(&desk, "declare", &mut yes).ends(0, "");
    client.declared(&desk, PAGE).ends(1, "exactly what was agreed to. Not published yet");
    client.declared(&desk, &format!("{PAGE} Your answers are published.")).ends(0, "Published: ");
    let crash =
        "Edit Crash Data Analytics, App Functionality. Not linked to the user. Not used for tracking. ";
    for (from, to, says) in [
        ("Analytics, App Functionality", "App Functionality", "other answers about Crash Data"),
        ("Not linked to the user", "Linked to the user", "other answers about Crash Data"),
        ("Not used for tracking", "Used for tracking", "other answers about Crash Data"),
        (crash, "", "other answers about Crash Data"),
        (crash, "Set Up Crash Data ", "Crash Data isn't set up"),
        (
            "Product Page",
            "Edit Name Analytics. Linked to the user. Used for tracking. Product Page",
            "about Name",
        ),
        (
            "Edit Email",
            "Edit Sleep Data Analytics. Linked to the user. Used for tracking. Edit Email",
            "isn't known here",
        ),
        (
            "Product Page",
            "Edit Sleep Data Analytics. Linked to the user. Used for tracking. Product Page",
            "isn't known here",
        ),
        (
            PAGE,
            "Notes. Edit Sleep Data Analytics. Linked to the user. Used for tracking.",
            "isn't known here",
        ),
        ("Not used for tracking.", "Not used for track…", "can't be read whole"),
        ("Notes App Store", "Other App Store", "doesn't name the app"),
        (PAGE, "Notes. Loading", "shows no answers"),
        (PAGE, "Notes. Data Not Collected", "other answers about Crash Data, Email Address"),
    ] {
        assert!(PAGE.contains(from), "{from}");
        // Published or not: other answers are other answers.
        for end in ["", " Your answers are published."] {
            let page = PAGE.replace(from, to) + end;
            client.declared(&desk, &page).ends(2, says).ends(2, "Don't publish");
        }
    }
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());
}

/// A yes is for these answers, this app and this day.
#[test]
fn a_yes_covers_nothing_else() {
    let (desk, fake) = (desk(PRIVACY), apple());
    agree(&desk, &fake);
    declared(&desk, PAGE, &fake).ends(1, "Not published yet");
    let then = desk.now.get();
    for (now, code) in [(then + 86_399, 1), (then + 86_400, 4), (then - 1, 4)] {
        desk.now.set(now);
        assert_eq!(declared(&desk, PAGE, &fake).code, code, "{now}");
    }
    desk.now.set(then);
    // Other answers in the brief, also when the page shows them.
    let desk = desk.with("linked = false", "linked = true");
    let page = PAGE.replace("Not linked", "Linked");
    declared(&desk, &page, &fake).ends(4, "Nobody has agreed");
    let desk = desk.with("linked = true", "linked = false");
    declared(&desk, PAGE, &fake).ends(1, "");
    let desk = desk.with("com.example.notes", "com.example.notes2");
    declared(&desk, PAGE, &fake).ends(4, "Nobody has agreed");
}

/// Two apps on one day: the later yes doesn't hide the earlier one.
#[test]
fn each_app_has_its_own_yes() {
    let mut client = Client::new(apple());
    let first = desk(PRIVACY);
    let other = desk(PRIVACY).with("com.example.notes", "com.example.notes.pro").with("\"1001\"", "\"1002\"");
    client.run(&first, "declare", &mut yes).ends(0, "");
    client.run(&other, "declare", &mut yes).ends(0, "");
    client.declared(&first, PAGE).ends(1, "Not published yet");
    client.declared(&other, PAGE).ends(1, "Not published yet");
}

/// A no takes back an earlier yes to the same answers, even one of the same second.
#[test]
fn a_no_ends_an_earlier_yes() {
    let desk = desk(PRIVACY);
    let mut client = Client::new(apple());
    client.run(&desk, "declare", &mut yes).ends(0, "");
    client.declared(&desk, PAGE).ends(1, "");
    let mut no = |_: &str| answer("decline", &Value::Null, &json!({"dev.purepoint/answered-by": "person"}));
    client.run(&desk, "declare", &mut no).ends(4, "didn't allow it");
    client.declared(&desk, PAGE).ends(4, "Nobody has agreed");
    // A yes to the first part alone is none.
    let mut first = |q: &str| if q.contains("(1 of") { yes(q) } else { no(q) };
    client.run(&desk, "declare", &mut first).ends(4, "");
    client.declared(&desk, PAGE).ends(4, "Nobody has agreed");
    for _ in 0..12 {
        client.run(&desk, "declare", &mut yes).ends(0, "");
        client.declared(&desk, PAGE).ends(1, "");
    }
}

#[test]
fn a_code_is_for_these_answers() {
    let (desk, fake) = (desk(PRIVACY), apple());
    let code = desk.run("declare", &fake).ends(1, "Crash Data: not linked").code_said();
    let desk = desk.with("linked = false", "linked = true");
    let ran = desk.run_args(&["declare", &code], &fake, &secret).ends(1, "for other answers");
    assert!(ran.said.contains("Crash Data: linked"), "{}", ran.said);
    declared(&desk, PAGE, &fake).ends(4, "Nobody has agreed");
}

#[test]
fn what_is_open_or_wrong_in_the_answers_is_asked() {
    let fake = apple();
    for (from, to, asks) in [
        (PRIVACY, "", "privacy.collects: "),
        ("collects = true\n", "", "privacy.collects: "),
        ("collects = true", "collects = false", "Which is true?"),
        ("linked = false\n", "", "\"Crash Data\".linked: "),
        ("tracking = false\n", "", "\"Crash Data\".tracking: "),
        ("\"App Functionality\", \"Analytics\"", "", "\"Crash Data\".purposes: "),
        ("\"Analytics\"", "\"Selling\"", "\"Crash Data\".purposes: "),
        ("\"Email Address\"", "\"Shoe Size\"", "Apple has no such type"),
    ] {
        let desk = desk(&PRIVACY.replace(from, to));
        for command in ["declare", "declared"] {
            let ran =
                if command == "declare" { desk.run(command, &fake) } else { declared(&desk, PAGE, &fake) };
            ran.ends(2, asks);
        }
        // `check` speaks of them once they are begun.
        if !from.contains("[privacy]") {
            desk.run("check", &fake).ends(2, asks);
        }
    }
    let none = desk("\n[privacy]\ncollects = true\n");
    none.run("declare", &fake).ends(2, "privacy.types: which types");
    assert_eq!(*fake.log.borrow(), Vec::<String>::new());
}

#[test]
fn what_a_new_app_needs_is_asked() {
    let new = "\n[new_app]\nname = \"Notes\"\nlanguage = \"en-US\"\nsku = \"notes-1\"\naccess = \"LIMITED\"\n\
               people = [\"Ada Example\"]\n";
    let fake = apple();
    desk(new).run("check", &fake).ends(0, "complete");
    for (from, to, asks) in [
        ("name = \"Notes\"\n", "", "new_app.name: "),
        ("name = \"Notes\"", "name = \"Other\"", "is \"Notes\". Which?"),
        ("\"en-US\"", "\"safe\"", "new_app.language: "),
        ("\"en-US\"", "\"fr-FR\"", "no texts in fr-FR"),
        ("\"notes-1\"", "\"notes 1\"", "new_app.sku: "),
        ("\"LIMITED\"", "\"FULL\"", "new_app.people: only"),
        ("[\"Ada Example\"]", "[]", "new_app.people: who"),
        ("\"LIMITED\"", "\"SOME\"", "new_app.access: "),
    ] {
        desk(&new.replace(from, to)).run("check", &fake).ends(2, asks);
    }
}

/// The page's text belongs to `declared` and to nothing else, and has an end.
#[test]
fn the_tool_takes_a_page_for_declared_only() {
    let desk = desk(PRIVACY);
    let mut client = Client::new(apple());
    let brief = desk.dir.join("brief.toml");
    for (tool, given) in [
        ("look", json!({"command": "check", "brief": brief, "page": PAGE})),
        ("look", json!({"command": "declared", "brief": brief})),
        ("look", json!({"command": "declared", "brief": brief, "page": "x".repeat(200_001)})),
        ("run", json!({"command": "declare", "brief": brief, "page": PAGE})),
    ] {
        client.send(1, &json!({"name": tool, "arguments": given}));
        let said = client.hear();
        assert!(said["isError"] == true && said.to_string().contains("`page`"), "{said}");
    }
}
