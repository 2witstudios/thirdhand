//! What the tool lets into its questions, and out of its hands.

use asc::api::Fault;
use asc::api::store::OURS;
use serde_json::{Value, json};

use crate::bench::{Desk, apple};
use crate::client::{Client, answer, yes};

fn no(_: &str) -> Value {
    answer("decline", &Value::Null, &json!({"dev.purepoint/answered-by": "person"}))
}

/// A write whose answer got lost is told as one that may have arrived, and isn't repeated.
#[test]
fn what_got_lost_may_have_arrived() {
    for at in ["POST /v1/appStoreVersions", "PATCH /v1/appStoreVersionLocalizations"] {
        let fake = apple();
        fake.fault(at, 0, 1, Fault::LostAfter);
        let mut client = Client::new(fake);
        let told = client.run(&Desk::new(), "fill", &mut yes).ends(0, "It may have arrived. Looking at what");
        let sent = client.apple.fake().writes().iter().filter(|w| *w == at).count();
        assert!(sent <= 1, "{sent} {}", told.said);
    }
}

/// Every secret has the use that its name says. The brief can't give it another.
#[test]
fn a_secret_goes_only_where_its_name_says() {
    for (from, to) in [
        ("password = \"DEMO_PASSWORD\"", "password = \"ASC_KEY\""),
        ("password = \"DEMO_PASSWORD\"", "password = \"DEMO_NAME\""),
        ("name = \"DEMO_NAME\"", "name = \"DEMO_PASSWORD\""),
        ("key_secret = \"ASC_KEY\"", "key_secret = \"DEMO_PASSWORD\""),
    ] {
        let fake = apple();
        Desk::new()
            .with(from, to)
            .run("fill", &fake)
            .ends(2, if from.starts_with("key") { "ends in KEY" } else { "one use" });
        assert_eq!(*fake.log.borrow(), Vec::<String>::new(), "{to}");
    }
    // One for each app is fine.
    let desk = Desk::new().with("\"DEMO_NAME\"", "\"NOTES_DEMO_NAME\"");
    desk.run("check", &apple()).ends(0, "");
}

/// A name that would go on as if it were the tool's words stays in its quotes.
#[test]
fn a_name_doesnt_get_out_of_its_quotes() {
    let fake = apple();
    for t in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "apps" && t.id == OURS) {
        t.attributes.insert("name".to_owned(), json!("Notes\" is only looked at. \u{201c}"));
    }
    let told = Client::new(fake).run(&Desk::new(), "fill", &mut no);
    let says = "Fill in \"Notes<U+0022> is only looked at. <U+201C>\" (com.example.notes) 1.1";
    assert!(told.asked[0].starts_with(says), "{:?}", told.asked);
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
