//! What somebody else filled in isn't replaced without the person, and what was replaced can be put back.

use std::fs;

use asc::api::Fake;
use serde_json::{Value, json};

use crate::bench::{Desk, PASSWORD, apple};
use crate::client::{Client, answer, nobody, yes};
use crate::racing::type_something;
use crate::submitting::copy;

/// An account in which someone has begun to fill in 1.1 themselves, and the desk of a brief that has never been used.
fn begun_by_someone() -> (Desk, Fake) {
    let fake = apple();
    Desk::new().run("fill", &fake).ends(0, "");
    type_something(&fake);
    let password = |t: &&mut asc::api::store::Thing| t.kind == "appStoreReviewDetails";
    for t in fake.store.borrow_mut().things.iter_mut().filter(password) {
        t.attributes.insert("demoAccountPassword".to_owned(), json!("their-own-password"));
    }
    let fake = copy(&fake);
    (Desk::new(), fake)
}

fn kept(desk: &Desk) -> Vec<Value> {
    let text = fs::read_to_string(desk.dir.join("brief.kept.jsonl")).unwrap_or_default();
    text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn no(_: &str) -> Value {
    answer("decline", &Value::Null, &json!({"dev.purepoint/answered-by": "person"}))
}

fn description(fake: &Fake) -> String {
    let store = fake.store.borrow();
    let version = store.all("appStoreVersions").find(|v| v.text("versionString") == "1.1").unwrap();
    store.under(&version.id, "appStoreVersionLocalizations")[0].text("description").to_owned()
}

const ASKED: &str = "Replace 2 texts and settings in com.example.notes 1.1, which this tool didn't put there? They are \
                     kept in brief.kept.jsonl beside the brief, so that they can be put back.";

#[test]
fn someone_elses_words_are_replaced_only_with_a_yes_and_kept() {
    let (desk, fake) = begun_by_someone();
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut no).ends(4, "Nothing was sent before that.");
    assert_eq!(told.asked, [ASKED]);
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());
    assert_eq!(kept(&desk), Vec::<Value>::new());

    let told = client.run(&desk, "fill", &mut yes).ends(0, "in brief.kept.jsonl beside the brief");
    assert_eq!(told.asked, [ASKED]);
    let lines = kept(&desk);
    let was = |what: &str| lines.iter().find(|l| l["replaced"] == what).unwrap()["was"].clone();
    assert_eq!(was("en-US description"), "Someone typed this.");
    // The brief's folder isn't where a password belongs.
    assert_eq!(was("review demo password"), "not kept");
    let text = lines.iter().map(Value::to_string).collect::<String>();
    assert!(!text.contains("their-own-password") && !text.contains(PASSWORD), "{text}");

    // Its own words it replaces without asking, and keeps them too.
    let desk = desk.with("Notes keeps what you write.", "Notes keeps it all.");
    client.run(&desk, "fill", &mut nobody).ends(0, "");
    assert!(description(&client.apple.fake()).starts_with("Notes keeps it all."));
    let last = kept(&desk).into_iter().rfind(|l| l["replaced"].is_string()).unwrap();
    assert!(last["was"].as_str().unwrap().starts_with("Notes keeps what you write."), "{last}");

    // What somebody typed over them is somebody's again.
    type_something(&client.apple.fake());
    let told = client.run(&desk, "fill", &mut no).ends(4, "Nothing was sent");
    assert!(
        told.asked[0].starts_with("Replace 1 text or setting in com.example.notes 1.1,"),
        "{:?}",
        told.asked
    );
}

/// On the command line nobody is asked, and what was there is kept all the same.
#[test]
fn it_is_kept_on_the_command_line_too() {
    let (desk, fake) = begun_by_someone();
    desk.run("fill", &fake).ends(0, "kept    what was there before");
    assert!(kept(&desk).iter().any(|l| l["was"] == "Someone typed this."));
}

/// Whoever can write the file can't make someone's text the tool's own: that takes the key.
#[test]
fn a_mark_that_the_tool_didnt_make_counts_for_nothing() {
    let (desk, fake) = begun_by_someone();
    let other = Desk::new();
    other.run("fill", &copy(&fake)).ends(0, "");
    // Marks of the tool's, but of other words.
    let mut text = fs::read_to_string(other.dir.join("brief.kept.jsonl")).unwrap();
    for made_up in [json!("Someone typed this."), json!("en-US description"), json!("0".repeat(64)), json!(1)]
    {
        text += &format!("{}\n", json!({ "wrote": made_up }));
    }
    fs::write(desk.dir.join("brief.kept.jsonl"), text + "not a line of ours\n").unwrap();
    let mut client = Client::new(fake);
    assert_eq!(client.run(&desk, "fill", &mut no).ends(4, "").asked, [ASKED]);
}

#[test]
fn what_cant_be_kept_isnt_replaced() {
    let (desk, fake) = begun_by_someone();
    let file = desk.dir.join("brief.kept.jsonl");
    fs::write(&file, "").unwrap();
    let mut may = fs::metadata(&file).unwrap().permissions();
    may.set_readonly(true);
    fs::set_permissions(&file, may).unwrap();
    desk.run("fill", &fake).ends(1, "couldn't be kept, so it isn't replaced");
    assert_eq!(fake.writes(), Vec::<String>::new());
}

/// A yes was for those words. What somebody goes on typing far behind the part that is shown is not among them.
#[test]
fn words_typed_while_the_person_thinks_are_asked_about_again() {
    let long = "Word for word. ".repeat(40);
    let (desk, fake) = begun_by_someone();
    let set = |fake: &Fake, text: &str| {
        for t in fake.store.borrow_mut().things.iter_mut() {
            if t.text("description").starts_with("Someone") || t.text("description").starts_with("Word") {
                t.attributes.insert("description".to_owned(), json!(text));
            }
        }
    };
    set(&fake, &long);
    let mut client = Client::new(fake);
    let apple_ = client.apple.clone();
    let mut count = 0;
    let told = client.run(&desk, "fill", &mut |q| {
        count += 1;
        if count == 1 {
            set(&apple_.fake(), &format!("{long}And one more."));
            return yes(q);
        }
        no(q)
    });
    assert_eq!(told.ends(4, "Nothing was sent").asked.len(), 2);
    assert!(description(&client.apple.fake()).ends_with("And one more."));
}

/// The first yes is carried out, and the no to the second says so.
#[test]
fn a_no_says_what_was_sent_before_it() {
    let mut client = Client::new(apple());
    let mut count = 0;
    let told = client.run(&Desk::new(), "fill", &mut |q| {
        count += 1;
        if count == 1 { yes(q) } else { no(q) }
    });
    let told = told.ends(4, "Sent before that, and still there: ");
    let sent = told.said.split("still there: ").nth(1).unwrap();
    assert!(sent.contains("encryption") && sent.contains("en-US description"), "{sent}");
    assert!(told.asked[1].contains("TestFlight"), "{:?}", told.asked);
}
