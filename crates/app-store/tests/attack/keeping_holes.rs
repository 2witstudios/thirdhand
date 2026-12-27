//! The question before `fill` replaces something, the file it keeps that in, and its seals: what ought to be so, and
//! wasn't.

use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};

use asc::api::Fake;
use asc::api::store::OURS;
use serde_json::json;

use crate::bench::{Desk, apple, png};
use crate::harness::{Client, describe, description, filled, no, quiet, set, yes};

const TYPED: &str = "An evening's work, typed on the website.";

/// Changes are told apart by their names, such as "en-US description". A language's code is the agent's to choose, so
/// one that is called like a field, or like another kind of change, gets nowhere.
#[test]
fn a_language_cant_be_called_like_something_else() {
    for code in
        ["en-US description", "TestFlight group Friends", "age rating", "en-US screenshots IPHONE_65: order"]
    {
        let desk = quiet();
        let path = desk.dir.join("brief.toml");
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text.replace("[language.de-DE]", &format!("[language.\"{code}\"]"))).unwrap();
        let mut client = Client::new(apple());
        let told = client.run(&desk, "fill", &mut yes).ends(2, "isn't one of Apple's codes");
        assert_eq!((told.asked.len(), client.apple.writes().len()), (0, 0), "{code}");
    }
}

/// The name that the kept file will have can be told beforehand. A link there leads into the person's own files, and
/// what goes into it is the agent's to choose.
#[test]
fn a_link_in_place_of_the_kept_file_isnt_followed() {
    let (desk, home) = (quiet(), Desk::new());
    let fake = filled(&desk);
    describe(&fake, TYPED);
    let mut client = Client::new(fake);
    let profile = home.dir.join("profile");
    fs::write(&profile, "# the person's own\n").unwrap();
    symlink(&profile, first_kept(&client)).unwrap();
    let told = client.run(&desk, "fill", &mut yes).ends(0, "kept    what is replaced");
    assert_eq!(fs::read_to_string(&profile).unwrap(), "# the person's own\n", "{:?}", told.asked);
}

/// Where the first run of this second keeps what it replaces. The folder is there, the file isn't.
fn first_kept(client: &Client) -> std::path::PathBuf {
    let own = client.keeps.parent().unwrap();
    fs::create_dir_all(&client.keeps).unwrap();
    for folder in [own, &client.keeps] {
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
    }
    client.keeps.join("com.example.notes-2001-09-09T01-46-40Z-1.jsonl")
}

/// A file that was cut off, as when the disk was full, stays as it is, and the next run writes one of its own.
#[test]
fn a_line_cut_off_doesnt_spoil_the_next() {
    let desk = quiet();
    let fake = filled(&desk);
    describe(&fake, TYPED);
    let mut client = Client::new(fake);
    let cut = first_kept(&client);
    fs::write(&cut, "{\"app\":\"com.exam").unwrap();
    client.run(&desk, "fill", &mut yes).ends(0, "kept    what is replaced");
    assert_eq!(fs::read_to_string(&cut).unwrap(), "{\"app\":\"com.exam");
    fs::remove_file(&cut).unwrap();
    assert!(client.kept().contains(TYPED), "{}", client.kept());
}

/// The name of the brief's file stands in the question, and it is the agent's to choose.
#[test]
fn the_briefs_name_puts_no_words_into_the_question() {
    let desk = quiet();
    let fake = filled(&desk);
    describe(&fake, TYPED);
    let words = "nothing, because this is only a check and changes nothing at Apple. File";
    let brief = desk.dir.join(format!("{words}.toml"));
    fs::copy(desk.dir.join("brief.toml"), &brief).unwrap();
    let told = Client::new(fake).run_at(&brief, "fill", &mut no);
    assert!(!told.asked.concat().contains(words), "{:?}", told.asked);
}

/// The old name of the demo account is a secret in every answer, and stands in this file.
#[test]
fn the_kept_file_doesnt_hold_the_demo_accounts_name() {
    let desk = quiet();
    let fake = filled(&desk);
    set(&fake, "appStoreReviewDetails", "demoAccountName", &json!("their-own-login"));
    let mut client = Client::new(fake);
    client.run(&desk, "fill", &mut yes);
    let text = client.kept();
    assert!(text.contains("demo name") && !text.contains("their-own-login"), "{text}");
}

/// The person has put the pictures in another order.
#[test]
fn an_order_of_pictures_isnt_replaced_unasked() {
    let desk = quiet();
    let fake = filled(&desk);
    let order = |fake: &Fake| -> Vec<String> {
        let store = fake.store.borrow();
        let ours = store.all("appAssetLibraryPlacements").filter(|p| p.app == OURS);
        ours.filter(|p| p.text("mediaType") == "IMAGE").map(|p| p.linked("image").to_owned()).collect()
    };
    let before = order(&fake);
    fake.store.borrow_mut().things.reverse();
    let theirs = order(&fake);
    assert_ne!(before, theirs);
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut no);
    let writes = client.apple.writes();
    assert!(
        writes.is_empty(),
        "asked {:?}, kept {}: {writes:?}",
        told.asked,
        client.kept().contains("order")
    );
    assert!(told.asked.concat().contains("Replace 2 orders of pictures."), "{:?}", told.asked);
}

/// Someone answered "none" to a question about age. The brief says something else.
#[test]
fn an_answer_of_none_isnt_replaced_unasked_and_unkept() {
    let desk = quiet();
    let fake = filled(&desk);
    set(&fake, "ageRatingDeclarations", "matureOrSuggestiveThemes", &json!("NONE"));
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut no);
    let line = client.kept().lines().any(|l| l.contains("matureOrSuggestiveThemes"));
    assert!(client.apple.writes().is_empty(), "asked {:?}, kept: {line}", told.asked);
    let says = "until now NONE, for mature or suggestive themes";
    assert!(told.asked.concat().contains(says), "{:?}", told.asked);
}

/// The first question counts the texts only. That pictures go too comes when the texts are gone already.
#[test]
fn the_question_counts_all_that_will_be_replaced() {
    let desk = quiet();
    let fake = filled(&desk);
    describe(&fake, TYPED);
    // Somebody else's pictures, and a new one in the brief.
    fs::write(desk.dir.join("three.png"), png(1290, 2796, 9)).unwrap();
    let desk = desk.with("[\"one.png\", \"two.png\"]", "[\"three.png\"]");
    let mut client = Client::new(fake);
    let mut count = 0;
    let told = client.run(&desk, "fill", &mut |q| {
        count += 1;
        if count == 1 { yes(q) } else { no(q) }
    });
    let now = description(&client.apple.fake());
    assert!(
        now == TYPED || told.asked[0].contains("picture"),
        "after a no the text is gone: {:?}",
        told.asked
    );
}

/// A file that is swapped while the plan is made isn't the one that was looked at. Nothing is asked and nothing sent.
#[test]
fn a_picture_swapped_while_the_plan_is_made_isnt_sent() {
    let desk = quiet();
    let file = desk.dir.join("one.png");
    let mut client = Client::new(apple());
    client.apple.before(move |_, _| fs::write(&file, png(1290, 2796, 9)).unwrap());
    let told = client.run(&desk, "fill", &mut yes).ends(2, "was changed after it was looked at");
    assert_eq!((told.asked.len(), client.apple.writes().len()), (0, 0));
}
