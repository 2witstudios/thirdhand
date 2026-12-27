//! From a brief to a version that is filled in, read back, and not submitted.

use std::fs;
use std::path::Path;

use app_store::brief::{Brief, PARTS};
use app_store::check::check;
use serde_json::{Value, json};

use crate::bench::{Desk, apple, build, png, result};
use asc::api::Fake;
use asc::api::store::{NEIGHBOUR, OURS, to};

/// The slot of most tests.
const SLOT: &str = "IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE";

#[test]
fn a_whole_brief_is_filled_in_and_read_back() {
    let (desk, fake) = (Desk::new(), apple());
    let ran = desk.run("fill", &fake).ends(0, "as the brief says, read back from Apple");
    for line in ["same    en-US description", "same    build", "same    TestFlight group Friends"] {
        assert!(ran.said.contains(line), "{line} in\n{}", ran.said);
    }
    let store = fake.store.borrow();
    let ours = |t: &&asc::api::store::Thing| t.app == OURS;
    let version =
        store.all("appStoreVersions").filter(ours).find(|v| v.text("versionString") == "1.1").unwrap();
    assert_eq!(version.text("releaseType"), "SCHEDULED");
    assert_eq!(version.text("copyright"), "2026 Example Ltd");
    let words = store.all("appStoreVersionLocalizations");
    let words = words.filter(|l| l.linked("appStoreVersion") == version.id).collect::<Vec<_>>();
    assert_eq!(words.len(), 2);
    let english = words.iter().find(|l| l.text("locale") == "en-US").unwrap();
    assert_eq!(
        english.text("description"),
        "Notes keeps what you write.\n\nIt \"just works\" \\ offline, too: 1 < 2 & done."
    );
    // Two languages share a picture, which is at Apple once.
    assert_eq!(store.all("appAssetLibraryImages").count(), 3);
    assert_eq!(store.all("appAssetLibraryPlacements").count(), 5);
    assert_eq!(store.all("reviewSubmissions").count(), 0);
    drop(store);
    assert_eq!(*fake.trespasses.borrow(), Vec::<String>::new());
}

#[test]
fn a_second_run_changes_nothing() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "read back");
    let before = fake.writes().len();
    desk.run("fill", &fake).ends(0, "Nothing was changed.");
    desk.run("compare", &fake).ends(0, "Nothing was changed.");
    assert_eq!(fake.writes().len(), before);
}

#[test]
fn compare_says_what_differs_and_changes_nothing() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("compare", &fake).ends(1, "differs version: Apple has nothing, the brief says \"1.1\"");
    assert_eq!(fake.writes(), Vec::<String>::new());
    desk.run("fill", &fake).ends(0, "");
    let desk = desk.with("Faster search.", "Faster search!");
    let ran = desk.run("compare", &fake);
    let ran = ran.ends(1, "en-US whats_new: Apple has \"Faster search.\", the brief says \"Faster search!\"");
    assert_eq!(ran.said.matches("differs").count(), 1, "{}", ran.said);
}

#[test]
fn another_order_or_picture_changes_only_that() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    let before = fake.writes().len();
    let desk = desk.with(r#"["one.png", "two.png"]"#, r#"["two.png", "one.png"]"#);
    desk.run("fill", &fake).ends(0, "");
    let new = fake.writes()[before..].to_vec();
    assert_eq!(new, ["POST /v1/appAssetLibraryPlacementOrderingRequests"]);
    // A new file at the first place: the old one goes, and the order is put right.
    std::fs::write(desk.dir.join("two.png"), png(1290, 2796, 9)).unwrap();
    desk.run("fill", &fake).ends(0, "");
    desk.run("compare", &fake).ends(0, &format!("en-US screenshots {SLOT}: 2 in order"));
}

#[test]
fn a_brief_with_gaps_is_a_list_of_questions() {
    let fake = apple();
    for (from, to, question) in [
        ("com.example.notes", "", "app.bundle_id: what is it?"),
        ("issuer-1", "", "access.issuer_id: what is it?"),
        ("first = false\n", "", "release.first: is this the first version"),
        ("subtitle = \"Write it down\"\n", "", "language.en-US.subtitle: what should it be?"),
        ("phased = true\n", "", "release.phased: what should it be?"),
        ("sharedLocation = false\n", "", "age_rating.sharedLocation: true or false?"),
        ("contests = \"NONE\"", "contests = \"RARELY\"", "isn't NONE, INFREQUENT or FREQUENT"),
        ("[testflight]\ngroups = [\"Friends\"]\n", "", "testflight: what should it be?"),
        ("leave = []", "leave = [\"subtitle\"]", "gives it and also says to leave it"),
        ("leave = []", "leave = [\"cost\"]", "there is no \"cost\""),
        ("\"Faster search.\"", "\"TODO\"", "placeholder"),
        ("T09:00:00Z", "T09:30:00Z", "isn't a full hour"),
        (
            "secondary = \"UTILITIES\"",
            "secondary = \"\"\nprimary_sub = [\"A\", \"B\", \"C\"]",
            "two is the most",
        ),
        ("notes,write,paper", &"schön,".repeat(16), "bytes, and 100 is the most"),
        ("date = 2027-01-10T09:00:00Z", "date = 2027-01-10", "a time zone"),
        ("\"SCHEDULED\"", "\"MANUAL\"", "release.date: only for"),
        ("\"one.png\"", "\"gone.png\"", "gone.png: there is no such file"),
        ("\"one.png\"", "\"two.png\"", "the same picture is already in this slot"),
        ("[\"tour.mp4\"]", "[\"one.png\"]", "previews are videos"),
        ("+1 202", "202", "a number with + and the country"),
        ("phased = true", "phased = true\nprice = 3", "unknown field `price`"),
        ("version = \"1.1\"", "version = 1.1", "expected a string"),
    ] {
        Desk::new().with(from, to).run("fill", &fake).ends(2, question);
    }
    assert_eq!(*fake.log.borrow(), Vec::<String>::new(), "nothing is sent for a brief with gaps");
}

#[test]
fn the_empty_brief_of_the_skill_asks_for_everything() {
    let (desk, fake) = (Desk::new(), apple());
    fs::write(desk.dir.join("brief.toml"), include_str!("../../../../skills/app-store/brief.toml")).unwrap();
    let ran = desk.run("fill", &fake).ends(2, "app.bundle_id: what is it?");
    for part in ["app.platform", "access.key_id", "release.version", "release.first", "Which languages?"] {
        assert!(ran.said.contains(part), "{part} in {}", ran.said);
    }
    for part in PARTS.iter().filter(|p| !p.starts_with("other_")) {
        let text = Brief::read(include_str!("../../../../skills/app-store/brief.toml")).unwrap();
        assert!(!text.leaves(part), "{part} is left without asking");
    }
    assert_eq!(*fake.log.borrow(), Vec::<String>::new());
}

/// Notepad ends lines in two signs and can put a mark before the first. Apple gets the same, and so nothing new.
#[test]
fn a_brief_written_on_windows_says_the_same() {
    let (desk, fake) = (Desk::new(), apple());
    let desk = desk
        .with("notes = \"", "notes = \"\"\"First line.\nSecond line. ")
        .with("\ndemo_needed", "\"\"\ndemo_needed");
    desk.run("fill", &fake).ends(0, "read back");
    let path = desk.dir.join("brief.toml");
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains('\r'));
    fs::write(&path, format!("\u{feff}{}", text.replace('\n', "\r\n"))).unwrap();
    desk.run("fill", &fake).ends(0, "Nothing was changed.");
    let notes = fake.store.borrow().all("appStoreReviewDetails").next().unwrap().text("notes").to_owned();
    assert!(notes.starts_with("First line.\nSecond line."), "{notes:?}");
    // What is wrong is still said with its line.
    fs::write(&path, "\u{feff}leave = []\r\n\r\n[app]\r\nname = 1\r\n").unwrap();
    desk.run("check", &fake).ends(2, "line 4 of the brief");
}

/// With its examples in place, it holds every part there is, and nothing the tool doesn't know.
#[test]
fn the_empty_brief_of_the_skill_shows_every_part() {
    let text = include_str!("../../../../skills/app-store/brief.toml");
    let full: Vec<&str> = text.lines().map(|l| l.strip_prefix("#: ").unwrap_or(l)).collect();
    let brief = Brief::read(&full.join("\n")).unwrap();
    let found = check(&brief, Path::new("nowhere")).unwrap_err();
    // What is left to ask is what the examples can't say: which app, which key, and the files themselves.
    for question in &found {
        let known = ["app.", "access.", "release.version"].iter().any(|p| question.starts_with(p));
        assert!(known || question.contains("there is no such file"), "{question}");
    }
}

#[test]
fn what_only_apple_can_show_is_asked_before_anything_is_written() {
    for (from, to, question) in [
        ("first = false", "first = true", "release.first is true"),
        ("[language.de-DE]", "[language.fr-FR]", "in de-DE, which the brief doesn't mention"),
        ("[\"Friends\"]", "[\"Fiends\"]", "TestFlight group \"Fiends\": Apple has 0 groups"),
    ] {
        let (fake, mut desk) = (apple(), Desk::new());
        if from == "first = false" {
            desk = desk.with("phased = true", "phased = false");
            desk = desk
                .with("whats_new = \"Faster search.\"\n", "")
                .with("whats_new = \"Schnellere Suche.\"\n", "");
        }
        if from == "[language.de-DE]" {
            desk = desk
                .with("language.de-DE.s", "language.fr-FR.s")
                .with("language.de-DE.p", "language.fr-FR.p");
        }
        desk.with(from, to).run("fill", &fake).ends(2, question);
        assert_eq!(fake.writes(), Vec::<String>::new(), "{question}");
    }
}

#[test]
fn a_picture_of_the_wrong_size_or_an_unknown_slot() {
    let (desk, fake) = (Desk::new(), apple());
    std::fs::write(desk.dir.join("one.png"), png(100, 200, 1)).unwrap();
    desk.run("fill", &fake)
        .ends(2, "one.png is 100×200, and IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE takes only: 1290×2796");
    assert_eq!(fake.writes(), Vec::<String>::new(), "asked before the version is even made");
    let desk = Desk::new().with(SLOT, "IPHONE_65");
    desk.run("fill", &apple()).ends(2, "Apple has no slot IPHONE_65 for screenshots");
}

#[test]
fn compare_shows_before_the_version_exists_what_will_differ() {
    let (desk, fake) = (Desk::new(), apple());
    let ran = desk.run("compare", &fake).ends(1, "differs version");
    for what in [
        "en-US description",
        "de-DE keywords",
        "upload one.png",
        "primaryCategory",
        "age rating advertising",
        "phased",
        "review notes",
        "TestFlight group Friends",
    ] {
        let there = ran.said.lines().any(|l| l.starts_with("then ") && l.contains(what));
        assert!(there, "{what} in {}", ran.said);
    }
}

/// The owner's first test on a real account, run here first: an app with nothing but a fresh version.
#[test]
fn the_first_test_with_pictures_changes_only_pictures() {
    let fake = apple();
    fake.store
        .borrow_mut()
        .things
        .retain(|t| t.app != OURS || !["appStoreVersions", "builds"].contains(&t.kind.as_str()));
    let desk = Desk::new();
    let mut brief = include_str!("../../first-tests/pictures.toml").to_owned();
    for (name, value) in [
        ("BUNDLE_ID", "com.example.notes"),
        ("KEY_ID", "KEY1"),
        ("ISSUER_ID", "issuer-1"),
        ("LANGUAGE", "en-US"),
    ] {
        brief = brief.replace(&format!("%{name}%"), value);
    }
    fs::write(desk.dir.join("brief.toml"), brief.replace("picture.png", "one.png")).unwrap();
    desk.run("fill", &fake).ends(0, "read back from Apple");
    let kinds = ["/v1/appStoreVersions", "/v1/appStoreVersionLocalizations", "/v1/appAssetLibrary"];
    let writes = fake.writes();
    assert!(writes.iter().all(|w| kinds.iter().any(|k| w.contains(k))), "{writes:?}");
    desk.run("fill", &fake).ends(0, "Nothing was changed");
}

#[test]
fn an_emptied_slot() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    let before = fake.writes().len();
    let desk = desk.with("[\"one.png\", \"two.png\"]", "[\"three.png\"]");
    fs::write(desk.dir.join("three.png"), png(1290, 2796, 9)).unwrap();
    desk.run("compare", &fake)
        .ends(1, "then    en-US screenshots IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE: placement ");
    desk.with("[\"three.png\"]", "[]").run("fill", &fake).ends(0, "read back");
    let writes = fake.writes()[before..].to_vec();
    assert!(writes.len() == 2 && writes.iter().all(|w| w.starts_with("DELETE")), "{writes:?}");
}

#[test]
fn a_build_left_alone_leaves_nothing_unsaid() {
    let desk = Desk::new().with("build = \"57\"\n", "").with("leave = []", "leave = [\"build\"]");
    desk.run("fill", &apple()).ends(2, "encryption and testflight are about a build");
}

#[test]
fn categories_and_ages_apple_has_are_asked_about() {
    let (desk, fake) = (Desk::new(), apple());
    let game = json!({ "type": "appCategories", "id": "GAMES_WORD" });
    for t in fake.store.borrow_mut().things.iter_mut() {
        match t.kind.as_str() {
            "appInfos" => drop(t.links.insert("primarySubcategoryOne".to_owned(), game.clone())),
            "ageRatingDeclarations" => {
                drop(t.attributes.insert("kidsAgeBand".to_owned(), json!("NINE_TO_ELEVEN")))
            }
            _ => {}
        }
    }
    let ran = desk.run("fill", &fake).ends(2, "categories.primary_sub: Apple has GAMES_WORD");
    assert!(ran.said.contains("age_rating.kidsAgeBand: Apple has NINE_TO_ELEVEN"), "{}", ran.said);
    assert_eq!(fake.writes(), Vec::<String>::new());
    let desk = desk
        .with("primary = ", "primary_sub = []\nprimary = ")
        .with("lootBox", "kidsAgeBand = \"NINE_TO_ELEVEN\"\nlootBox");
    desk.run("fill", &fake).ends(0, "read back");
    desk.with("\"NINE_TO_ELEVEN\"", "\"\"").run("fill", &fake).ends(0, "read back");
}

#[test]
fn a_new_language_is_added() {
    let texts = "description = \"Notes garde tout.\"\nkeywords = \"notes\"\npromotional_text = \"\"\nwhats_new = \"Rapide.\"\n";
    let desk = Desk::new().with("[categories]", &format!("[language.fr-FR]\nname = \"Notes\"\nsubtitle = \"\"\nprivacy_policy_url = \"https://example.com/p\"\nsupport_url = \"https://example.com/h\"\nmarketing_url = \"\"\n{texts}[language.fr-FR.screenshots]\n[language.fr-FR.previews]\n[categories]"));
    let fake = apple();
    desk.run("fill", &fake).ends(0, "read back");
    assert!(fake.store.borrow().all("appStoreVersionLocalizations").any(|l| l.text("locale") == "fr-FR"));
}

#[test]
fn what_is_left_alone_stays() {
    let fake = apple();
    let desk = Desk::new().with("leave = []", "leave = [\"subtitle\", \"testflight\"]");
    let desk = desk.with("subtitle = \"Write it down\"\n", "").with("subtitle = \"Schreib es auf\"\n", "");
    desk.with("[testflight]\ngroups = [\"Friends\"]\n", "").run("fill", &fake).ends(0, "read back");
    let store = fake.store.borrow();
    assert!(store.all("appInfoLocalizations").all(|l| l.text("subtitle").is_empty()));
    assert!(store.all("betaGroups").all(|g| !g.links.contains_key("builds")));
}

#[test]
fn a_build_that_isnt_there_yet_leaves_the_rest_done() {
    let (desk, fake) = (Desk::new(), Fake::new());
    desk.run("fill", &fake).ends(1, "waiting build 57 of 1.1 isn't at Apple yet");
    desk.run("fill", &fake).ends(1, "0 differ, 0 come after that, 0 for app-store store, 1 to wait for");
    build(&fake, "VALID", Value::Null);
    desk.run("fill", &fake).ends(0, "3 writes.");
}

#[test]
fn a_build_that_failed_or_contradicts_the_brief() {
    let fake = Fake::new();
    build(&fake, "INVALID", Value::Null);
    Desk::new().run("fill", &fake).ends(1, "\"INVALID\" at Apple: upload a new one");
    let fake = Fake::new();
    build(&fake, "VALID", json!(true));
    Desk::new().run("fill", &fake).ends(2, "Which is true?");
}

#[test]
fn a_version_in_review_is_not_touched() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    for v in fake.store.borrow_mut().things.iter_mut().filter(|t| t.text("versionString") == "1.1") {
        v.attributes.insert("appVersionState".to_owned(), json!("IN_REVIEW"));
    }
    let before = fake.writes().len();
    desk.with("Faster", "Slower").run("fill", &fake).ends(2, "\"IN_REVIEW\" and can't be changed now");
    assert_eq!(fake.writes().len(), before);
}

#[test]
fn another_unfinished_version_is_asked_about() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    desk.with("version = \"1.1\"", "version = \"1.2\"")
        .run("fill", &fake)
        .ends(2, "unfinished version \"1.1\"");
}

#[test]
fn only_the_app_the_brief_names() {
    let (desk, fake) = (Desk::new().with("\"1001\"", "\"1002\""), apple());
    desk.run("fill", &fake).ends(2, "Not allowed by this tool: com.example.notes is app 1001");
    let desk = Desk::new().with("com.example.notes", "com.example.note");
    desk.run("fill", &fake).ends(4, "no app with the bundle ID com.example.note that");
    assert_eq!(fake.writes(), Vec::<String>::new());
    // The neighbour's things look the same in every way but their app.
    let store = fake.store.borrow();
    assert_eq!(store.all("appStoreVersions").filter(|v| v.app == NEIGHBOUR).count(), 1);
}

#[test]
fn what_apple_changes_by_itself_is_noticed() {
    let (desk, mut fake) = (Desk::new(), apple());
    fake.mangle = Some(("search", "Search"));
    desk.run("fill", &fake).ends(1, "Apple has \"Faster Search.\", the brief says \"Faster search.\"");
}

#[test]
fn a_whole_submission_is_possible_on_the_practice_copy() {
    // The tool can't do this yet; the copy has to be ready for when it can.
    use app_store::apple::{APPLE, Apple};
    use app_store::secrets::{Key, Secrets};
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    let secrets = std::cell::RefCell::new(Secrets::default());
    let key = Key::read(&asc::api::key(), "KEY1", Some("issuer-1")).unwrap();
    let tool = Apple::new(&fake, APPLE, key, crate::bench::FAST, &secrets);
    tool.open("com.example.notes", None).unwrap();
    let body = json!({ "data": { "type": "reviewSubmissions", "relationships": { "app": { "data": to("apps", OURS) } } } });
    let refused = tool.write("POST", "/v1/reviewSubmissions", &body).unwrap_err();
    assert!(refused.to_string().contains("Not allowed by this tool"), "{refused}");
    let version = result_id(&fake, "1.1");
    let (_, made) = fake.change("POST", &["reviewSubmissions"], &body).unwrap();
    let submission = made["data"]["id"].as_str().unwrap().to_owned();
    let item = json!({ "data": { "type": "reviewSubmissionItems", "relationships": {
        "reviewSubmission": { "data": to("reviewSubmissions", &submission) },
        "appStoreVersion": { "data": to("appStoreVersions", &version) } } } });
    fake.change("POST", &["reviewSubmissionItems"], &item).unwrap();
    let send = json!({ "data": { "type": "reviewSubmissions", "id": submission, "attributes": { "submitted": true } } });
    let (_, sent) = fake.change("PATCH", &["reviewSubmissions", &submission], &send).unwrap();
    assert_eq!(sent["data"]["attributes"]["state"], "WAITING_FOR_REVIEW");
    assert!(result(&fake).iter().any(|t| t.contains("\"appVersionState\":\"WAITING_FOR_REVIEW\"")));
}

fn result_id(fake: &Fake, version: &str) -> String {
    let store = fake.store.borrow();
    store.all("appStoreVersions").find(|v| v.text("versionString") == version).unwrap().id.clone()
}
