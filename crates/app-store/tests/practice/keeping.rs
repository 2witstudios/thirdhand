//! What somebody else filled in isn't replaced without the person, and what was replaced can be put back.

use std::fs;

use asc::api::Fake;
use asc::api::store::OURS;
use serde_json::{Value, json};

use crate::bench::{Desk, PASSWORD, apple, kept, png};
use crate::client::{Client, answer, once, yes};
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

fn no(_: &str) -> Value {
    answer("decline", &Value::Null, &json!({"dev.purepoint/answered-by": "person"}))
}

fn description(fake: &Fake) -> String {
    let store = fake.store.borrow();
    let version = store.all("appStoreVersions").find(|v| v.text("versionString") == "1.1").unwrap();
    store.under(&version.id, "appStoreVersionLocalizations")[0].text("description").to_owned()
}

const ASKED: &str = "Fill in \"Notes\" (com.example.notes) 1.1 for iOS? Give App Review the demo \
                     account. Replace 1 text or setting: description (en-US). A copy of what is replaced is saved on this computer first. \
                     The old demo account can't be saved.";

#[test]
fn what_is_there_is_replaced_only_with_a_yes_and_kept() {
    let (desk, fake) = begun_by_someone();
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut no).ends(4, "Nothing was sent.");
    assert_eq!(told.asked, [ASKED]);
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());
    assert!(!client.keeps.0.exists());

    let place = client.keeps.0.display().to_string();
    let told = client.run(&desk, "fill", &mut yes).ends(0, &format!("kept    what is replaced: {place}"));
    assert_eq!(told.asked, [ASKED]);
    let lines = kept(&client.keeps.0);
    let was = |what: &str| lines.iter().find(|l| l["replaced"] == what).unwrap()["was"].clone();
    assert_eq!(was("en-US description"), "Someone typed this.");
    // A secret has one use, and a file isn't it.
    assert_eq!(was("review demo password"), "not kept");
    let text = lines.iter().map(Value::to_string).collect::<String>();
    assert!(!text.contains("their-own-password") && !text.contains(PASSWORD), "{text}");

    // Whoever wrote it: the tool's own words are asked about and kept too, in a file of their own.
    let desk = desk.with("Notes keeps what you write.", "Notes keeps it all.");
    let told = client.run(&desk, "fill", &mut yes).ends(0, "");
    assert!(told.asked[0].contains("Replace 1 text or setting: description (en-US)."), "{:?}", told.asked);
    assert!(description(&client.apple.fake()).starts_with("Notes keeps it all."));
    assert_eq!(fs::read_dir(&client.keeps.0).unwrap().count(), 2);
    let last = kept(&client.keeps.0).pop().unwrap();
    assert!(last["was"].as_str().unwrap().starts_with("Notes keeps what you write."), "{last}");
}

/// On the command line nobody is asked, and what was there is kept all the same.
#[test]
fn it_is_kept_on_the_command_line_too() {
    let (desk, fake) = begun_by_someone();
    desk.run("fill", &fake).ends(0, "kept    what is replaced");
    assert!(kept(&desk.keeps()).iter().any(|l| l["was"] == "Someone typed this."));
    // An agent works where the brief lies.
    assert!(fs::read_dir(&desk.dir).unwrap().flatten().all(|f| !f.path().ends_with("brief.kept.jsonl")));
}

#[test]
fn what_cant_be_kept_isnt_replaced() {
    let (desk, fake) = begun_by_someone();
    fs::write(desk.dir.join("own"), "a file where the folder goes").unwrap();
    desk.run("fill", &fake).ends(1, "couldn't be kept, so nothing was replaced or sent");
    assert_eq!(fake.writes(), Vec::<String>::new());
}

/// A yes was for those words. What somebody goes on typing far behind the part that is shown is not among them.
#[test]
fn words_typed_while_the_person_thinks_arent_replaced() {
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
    let mut once = once();
    let told = client.run(&desk, "fill", &mut |q| {
        set(&apple_.fake(), &format!("{long}And one more."));
        once(q)
    });
    assert_eq!(told.ends(4, "changed en-US description").asked.len(), 2);
    assert_eq!(client.apple.fake().writes(), Vec::<String>::new());
    assert!(description(&client.apple.fake()).ends_with("And one more."));
}

/// A picture that somebody puts beside the others while the plan is carried out isn't taken out with them.
#[test]
fn a_picture_added_meanwhile_stays() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    fs::write(desk.dir.join("three.png"), png(1290, 2796, 9)).unwrap();
    let desk = desk.with("[\"one.png\", \"two.png\"]", "[\"three.png\"]");
    let mut client = Client::new(fake);
    let apple_ = client.apple.clone();
    let there = |fake: &Fake| fake.store.borrow().all("appAssetLibraryPlacements").count();
    let (mut before, mut once) = (0, once());
    client
        .run(&desk, "fill", &mut |q| {
            let fake = apple_.fake();
            if before > 0 {
                return once(q);
            }
            before = there(&fake);
            // The German picture, in the English place.
            let mut store = fake.store.borrow_mut();
            let of = |mark: &str| {
                let all = store.all("appAssetLibraryPlacements");
                all.filter(|p| p.text("placementType") == "APP_SCREENSHOT").find(|p| {
                    let text = p.linked("appStoreVersionLocalization");
                    store.things.iter().any(|t| t.id == text && t.text("locale") == mark)
                })
            };
            let (mut theirs, words) = (of("de-DE").unwrap().clone(), of("en-US").unwrap().links.clone());
            let words = words["appStoreVersionLocalization"].clone();
            theirs.links.insert("appStoreVersionLocalization".to_owned(), words);
            store.add(OURS, "appAssetLibraryPlacements", json!(theirs.attributes), json!(theirs.links));
            drop(store);
            once(q)
        })
        .ends(4, "changed en-US screenshots");
    assert_eq!(there(&client.apple.fake()), before + 1, "none is gone");
}

/// An order and an answer of "none" are somebody's work too.
#[test]
fn an_order_and_a_none_are_told_and_kept() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    fake.store.borrow_mut().things.reverse();
    let ages = |t: &&mut asc::api::store::Thing| t.kind == "ageRatingDeclarations" && t.app == OURS;
    for t in fake.store.borrow_mut().things.iter_mut().filter(ages) {
        t.attributes.insert("matureOrSuggestiveThemes".to_owned(), json!("NONE"));
    }
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut yes).ends(0, "");
    let states = "You state about age INFREQUENT, until now NONE, for mature or suggestive themes.";
    assert!(
        told.asked[0].contains("Replace 2 orders of pictures.") && told.asked[0].contains(states),
        "{:?}",
        told.asked
    );
    let lines = kept(&client.keeps.0);
    let was = |what: &str| {
        &lines.iter().find(|l| l["replaced"].as_str().unwrap().starts_with(what)).unwrap()["was"]
    };
    assert_eq!(was("age rating mature"), "NONE");
    assert!(was("en-US screenshots")[0].as_str().unwrap().starts_with("two.png"), "{lines:?}");
}
