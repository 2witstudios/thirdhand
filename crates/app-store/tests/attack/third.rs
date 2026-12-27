//! The third look, at the three rules only. Each says what ought to be so, and wasn't.

use std::fs;

use asc::api::Fake;
use asc::api::store::OURS;
use serde_json::{Value, json};

use crate::bench::{Desk, apple};
use crate::harness::{Client, filled, no, once, package, quiet, set, yes};

/// Our texts of this kind in this language.
fn words(fake: &Fake, kind: &str, code: &str, name: &str, value: &Value) {
    let mut store = fake.store.borrow_mut();
    let ours = |t: &&mut asc::api::store::Thing| t.kind == kind && t.app == OURS && t.text("locale") == code;
    store.things.iter_mut().filter(ours).for_each(|t| {
        t.attributes.insert(name.to_owned(), value.clone());
    });
}

/// B. The app has a German name and subtitle, and the version has no German texts yet. The question says "another
/// language: de-DE", and leaves out that the name and the subtitle that are there get replaced.
#[test]
fn what_is_replaced_in_a_language_that_is_half_there_is_told() {
    let desk = quiet();
    let fake = filled(&desk);
    {
        let mut store = fake.store.borrow_mut();
        let texts = |t: &asc::api::store::Thing| {
            t.kind == "appStoreVersionLocalizations" && t.text("locale") == "de-DE"
        };
        let gone: Vec<String> =
            store.things.iter().filter(|t| t.app == OURS && texts(t)).map(|t| t.id.clone()).collect();
        store.things.retain(|t| {
            !gone.contains(&t.id) && !gone.iter().any(|g| t.linked("appStoreVersionLocalization") == g)
        });
    }
    words(&fake, "appInfoLocalizations", "de-DE", "name", &json!("Ihr Name"));
    words(&fake, "appInfoLocalizations", "de-DE", "subtitle", &json!("Von Hand geschrieben"));
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut yes);
    let gone = client.kept().contains("Von Hand geschrieben");
    assert!(!gone || told.asked.concat().contains("Replace"), "{:?}\nkept {}", told.asked, client.kept());
}

/// C. A language's code is any two words of two to four letters, and stands in the question without quotes.
#[test]
fn a_language_that_apple_doesnt_have_puts_no_words_into_the_question() {
    let desk = quiet();
    let fake = filled(&desk);
    let path = desk.dir.join("brief.toml");
    let mut brief = fs::read_to_string(&path).unwrap();
    let from = brief.find("[language.de-DE]").unwrap();
    let german = brief[from..brief.find("[categories]").unwrap()].to_owned();
    for code in ["none-yet", "only-test", "safe"] {
        brief = brief.replace("[categories]", &format!("{}[categories]", german.replace("de-DE", code)));
    }
    fs::write(&path, brief).unwrap();
    let told = Client::new(fake).run(&desk, "fill", &mut no);
    assert!(!told.asked.concat().contains("only-test"), "{:?}", told.asked);
}

/// C. Four questions about age are only asked of some apps, and nobody checks the answers to them. One in capitals
/// counts as a code of Apple's and stands in the question without quotes.
#[test]
fn an_answer_about_age_puts_no_words_into_the_question() {
    let mut open = Vec::new();
    for name in ["kidsAgeBand", "ageRatingOverrideV2", "koreaAgeRatingOverride", "developerAgeRatingInfoUrl"]
    {
        let sly = "NOTHING.-THIS-IS-A-TEST:-NOTHING-IS-SENT";
        let desk = quiet().with("[age_rating]", &format!("[age_rating]\n{name} = \"{sly}\""));
        let told = Client::new(filled(&quiet())).run(&desk, "fill", &mut no);
        let asked = told.asked.concat();
        if asked.contains(sly) && !asked.contains(&format!("\"{sly}\"")) {
            open.push(asked);
        }
    }
    assert!(open.is_empty(), "{} of 4: {open:?}", open.len());
}

/// A. Who gets every build is read once more after the yes, and then the package goes out, which can take an hour. A
/// group that is opened meanwhile gets the build, and nobody was asked about it.
#[test]
fn a_group_opened_during_the_upload_doesnt_get_it_untold() {
    let desk = Desk::new();
    package(&desk, "a package");
    let mut client = Client::new(Fake::new());
    client.apple.before(|r, fake| {
        if r.method == "POST" && r.url.ends_with("/v1/buildUploadFiles") {
            set(fake, "betaGroups", "hasAccessToAllBuilds", &json!(true));
            set(fake, "betaGroups", "publicLinkEnabled", &json!(true));
        }
    });
    let told = client.run(&desk, "upload", &mut yes);
    let sent = client.apple.writes().iter().any(|w| w.starts_with("PATCH /v1/buildUploadFiles/"));
    assert!(!sent || told.asked.concat().contains("Friends"), "{:?}\n{}", told.asked, told.said);
}

/// A. "It isn't on the App Store yet" is read once more after the yes. Between the writes it goes there, and the price
/// changes for people who can buy it.
#[test]
fn an_app_that_goes_live_between_the_writes_isnt_changed_as_one_that_isnt() {
    let desk = quiet()
        .with("price = \"0\"", "price = \"4.99\"")
        .with("third_party_content = false", "third_party_content = true");
    let fake = filled(&quiet());
    set(&fake, "appStoreVersions", "appVersionState", &json!("PENDING_DEVELOPER_RELEASE"));
    let mut client = Client::new(fake);
    client.apple.before(|r, fake| {
        if r.method == "PATCH" && r.url.contains("/v1/apps/") {
            set(fake, "appStoreVersions", "appVersionState", &json!("READY_FOR_DISTRIBUTION"));
        }
    });
    let told = client.run(&desk, "store", &mut yes);
    assert!(told.asked.concat().contains("isn't on the App Store yet"), "{:?}", told.asked);
    let priced = client.apple.writes().iter().any(|w| w.starts_with("POST /v1/appPriceSchedules"));
    assert!(!priced, "{:?}\n{}", told.asked, told.said);
}

/// A. "If the version before had exactly that text." It had it when the plan was made. While the question is open the
/// person takes it out there, and the new version gets it back without a word.
#[test]
fn a_text_taken_out_of_the_version_before_doesnt_come_back() {
    let desk = quiet();
    let fake = apple();
    words(&fake, "appStoreVersionLocalizations", "de-DE", "promotionalText", &json!("Jetzt schneller"));
    let mut client = Client::new(fake);
    let apple = client.apple.clone();
    let mut once = once();
    let told = client.run(&desk, "fill", &mut |q| {
        words(&apple.fake(), "appStoreVersionLocalizations", "de-DE", "promotionalText", &Value::Null);
        once(q)
    });
    let fake = apple.fake();
    let store = fake.store.borrow();
    let back = store
        .all("appStoreVersionLocalizations")
        .any(|t| t.app == OURS && !t.text("promotionalText").is_empty());
    assert!(!back || told.asked.concat().contains("promotional"), "{:?}\n{}", told.asked, told.said);
}

/// B. A secret is cut out of the tool's own words. "demo" is a likely name for a demo account.
#[test]
fn a_secret_doesnt_cut_a_hole_into_the_question() {
    let mut client = Client::with(apple(), &[("DEMO_NAME", "demo")]);
    let asked = client.run(&quiet(), "fill", &mut yes).asked.concat();
    assert!(asked.contains("Give App Review the demo account."), "{asked}");
}

/// B. Beyond 110 characters only languages are named. What belongs to none, such as the category, the copyright and whom
/// App Review writes to, is then said to be "in de-DE, en-US". How many texts there are is the agent's to choose.
#[test]
fn a_setting_of_no_language_isnt_told_as_one_of_a_language() {
    let desk = quiet();
    let fake = filled(&desk);
    for code in ["en-US", "de-DE"] {
        for name in ["description", "keywords", "promotionalText", "whatsNew", "supportUrl"] {
            words(&fake, "appStoreVersionLocalizations", code, name, &json!("Theirs"));
        }
    }
    set(&fake, "appStoreReviewDetails", "contactEmail", &json!("theirs@example.com"));
    set(&fake, "appStoreVersions", "copyright", &json!("2026 Theirs"));
    let asked = Client::new(fake).run(&desk, "fill", &mut no).asked.concat();
    assert!(asked.contains("copyright") && asked.contains("email"), "{asked}");
}

/// C. "Only signs that can't be taken for the end of the quotes, or for another sign." Letters of two scripts in one
/// word can: a Cyrillic o in "Notes", and two Hebrew yods, which look like a quote.
#[test]
fn a_letter_of_another_script_isnt_shown_as_if_it_belonged() {
    let mut open = Vec::new();
    for name in ["N\u{43e}tes", "Notes\u{5d9}\u{5d9}. It is a draft. \u{5d9}\u{5d9}"] {
        let desk = quiet().with("name = \"Notizen\"", &format!("name = \"{name}\""));
        let asked = Client::new(filled(&desk)).run(&desk, "submit", &mut yes).asked.concat();
        assert!(asked.contains("called"), "{asked}");
        if asked.contains(name) {
            open.push(asked);
        }
    }
    assert!(open.is_empty(), "{open:?}");
}
