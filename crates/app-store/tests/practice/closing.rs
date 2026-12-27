//! What the tool says is its own, and what it lets into its questions.

use std::fs;

use asc::api::{Fake, Fault};
use serde_json::{Value, json};

use crate::bench::{Desk, apple};
use crate::client::{Client, answer, nobody, yes};

fn no(_: &str) -> Value {
    answer("decline", &Value::Null, &json!({"dev.purepoint/answered-by": "person"}))
}

/// Built by this tool with the key at hand, the package is named as what it is. The same note written by anyone isn't.
#[cfg(unix)]
#[test]
fn a_package_is_ours_only_with_our_seal() {
    let desk = crate::building::desk("local");
    crate::building::build(&desk).ends(0, "Nothing was uploaded");
    let asked = |desk: &Desk| Client::new(Fake::new()).run(desk, "upload", &mut no).asked.remove(0);
    assert!(asked(&desk).starts_with("Upload com.example.notes 1.1 build 57 for IOS to Apple?"));
    let note = desk.dir.join("made/IOS-1.1-57/made.json");
    let mut made: Value = serde_json::from_str(&fs::read_to_string(&note).unwrap()).unwrap();
    // Another package in its place, with the old seal.
    let file = desk.dir.join("made/IOS-1.1-57/export/Notes.ipa");
    fs::write(&file, "another app").unwrap();
    crate::uploading::package(&desk, "another app");
    let new: Value = serde_json::from_str(&fs::read_to_string(&note).unwrap()).unwrap();
    made["mark"] = new["mark"].clone();
    fs::write(&note, made.to_string()).unwrap();
    assert!(asked(&desk).contains("Nothing shows that this tool built it"));
}

/// An order this tool made is its own, and so are pictures whose successors aren't uploaded yet.
#[test]
fn its_own_order_and_pictures_need_no_question() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    let mut client = Client::new(fake);
    let desk = desk.with("[\"one.png\", \"two.png\"]", "[\"two.png\", \"one.png\"]");
    client.run(&desk, "fill", &mut nobody).ends(0, "wrote   en-US screenshots");
    let desk = desk.with("[\"two.png\", \"one.png\"]", "[\"one.png\", \"two.png\"]");
    client.run(&desk, "fill", &mut nobody).ends(0, "wrote   en-US screenshots");
    fs::write(desk.dir.join("three.png"), crate::bench::png(1290, 2796, 9)).unwrap();
    let desk = desk.with("[\"one.png\", \"two.png\"]", "[\"three.png\"]");
    client.run(&desk, "fill", &mut nobody).ends(0, "read back");
}

/// A write whose answer got lost is named after a no, and what it made is the tool's own.
#[test]
fn what_got_lost_and_arrived_is_said_after_a_no() {
    for at in ["POST /v1/appStoreVersions", "PATCH /v1/appStoreVersionLocalizations"] {
        let fake = apple();
        fake.fault(at, 0, 1, Fault::LostAfter);
        let mut client = Client::new(fake);
        let desk = Desk::new();
        let mut count = 0;
        let told = client.run(&desk, "fill", &mut |q| {
            count += 1;
            if q.starts_with("Give ") { no(q) } else { yes(q) }
        });
        let told = told.ends(4, "Sent before that, and still there: ");
        let sent = told.said.split("still there: ").nth(1).unwrap();
        assert!(sent.contains(if at.starts_with("POST") { "version" } else { "description" }), "{sent}");
        assert_eq!(count, 3, "{:?}", told.asked);
        // Nothing of it counts as somebody else's.
        let desk = desk.with("Notes keeps what you write.", "Notes keeps it all.");
        let desk = desk.with("Notizen bewahrt, was du schreibst.", "Notizen bewahrt alles.");
        let told = client.run(&desk, "fill", &mut no);
        assert!(told.asked.len() == 1 && told.asked[0].starts_with("Give "), "{:?}", told.asked);
    }
}

/// The app is asked about once. After a no it is asked about again.
#[test]
fn an_app_new_to_the_tool_is_asked_about_once() {
    let desk = Desk::new();
    let mut client = Client::new(apple());
    for _ in 0..2 {
        let told = client.run(&desk, "fill", &mut no).ends(4, "Nothing was sent before that.");
        assert!(told.asked[0].starts_with("Fill in com.example.notes 1.1"), "{:?}", told.asked);
        assert_eq!(client.apple.fake().writes(), Vec::<String>::new());
    }
    client.run(&desk, "fill", &mut yes).ends(0, "");
    let desk = desk.with("Notes keeps what you write.", "Notes keeps it all.");
    client.run(&desk, "fill", &mut nobody).ends(0, "");
}

#[test]
fn words_where_a_code_belongs_are_refused() {
    for (from, to, says) in [
        ("[language.en-US]", "[language.\"en-US description: x\"]", "isn't one of Apple's codes"),
        ("\"57\"", "\"57,58\"", "isn't one to three numbers"),
        ("\"com.example.notes\"", "\"com.example.notes, a test\"", "letters, digits, dots and hyphens"),
        ("IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE = [\"one", "\"a slot: x\" = [\"one", "names for a slot"),
        ("\"tour.mp4\"", "\"../tour.mp4\"", "outside the brief's folder"),
        ("\"tour.mp4\"", "\"/etc/hosts\"", "outside the brief's folder"),
    ] {
        let fake = apple();
        let desk = Desk::new().with(from, to);
        let desk = if from.starts_with("[lang") {
            desk.with("[language.en-US.screenshots]", "[language.\"en-US description: x\".screenshots]")
                .with("[language.en-US.previews]", "[language.\"en-US description: x\".previews]")
        } else {
            desk
        };
        desk.run("fill", &fake).ends(2, says);
        assert_eq!(*fake.log.borrow(), Vec::<String>::new(), "{to}");
    }
}

#[test]
fn the_key_is_no_demo_password() {
    let desk = Desk::new().with("password = \"DEMO_PASSWORD\"", "password = \"ASC_KEY\"");
    let fake = apple();
    desk.run("fill", &fake).ends(2, "App Review would get the key");
    assert_eq!(fake.writes(), Vec::<String>::new());
}
