//! The rules behind the holes of the third look, tried at the other places where they hold.

use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use app_store::lists::{AGE_EXTRA, LANGUAGES};
use asc::api::Fake;
use asc::api::store::OURS;
use serde_json::json;

use crate::bench::{Desk, apple};
use crate::harness::{Client, filled, no, once, package, quiet, set, yes};

/// Where these words stand, in this order.
#[track_caller]
fn in_order(asked: &[String], words: &[&str]) {
    let asked = asked.concat();
    let at = |w: &&str| asked.find(*w).unwrap_or_else(|| panic!("no \"{w}\" in {asked}"));
    let places: Vec<usize> = words.iter().map(at).collect();
    assert!(places.is_sorted(), "{words:?} {places:?} {asked}");
}

/// Whoever says yes to the first parts reads the last ones less well. So what reaches people comes first, then what
/// is said to Apple in their name, then what goes, and what only fills empty places comes last.
#[test]
fn what_reaches_people_is_asked_first() {
    let fake = apple();
    let group = json!({ "name": "All", "isInternalGroup": false, "hasAccessToAllBuilds": false, "publicLinkEnabled": true });
    let app = json!({ "app": asc::api::store::to("apps", OURS) });
    fake.store.borrow_mut().add(OURS, "betaGroups", group, app);
    let desk = Desk::new().with("[\"Friends\"]", "[\"Friends\", \"All\"]");
    let asked = Client::new(fake).run(&desk, "fill", &mut yes).asked;
    let words = [
        "Release it by itself on",
        "\"All\": its testers and anyone with its public link",
        "\"Friends\": its testers get it",
        "Tell Apple that build",
        "Give App Review the demo account",
        "You state about age",
        "Replace 6 texts",
        "A copy of what is replaced",
        "Create version 1.1",
        " empty text",
        "Add 5 pictures",
    ];
    in_order(&asked, &words);

    let desk = quiet()
        .with("price = \"0\"", "price = \"4.99\"")
        .with("third_party_content = false", "third_party_content = true");
    let asked = Client::new(apple()).run(&desk, "store", &mut no).asked;
    in_order(&asked, &["on the App Store", "The price", "You state that"]);

    let desk = Desk::new();
    let fake = filled(&desk);
    set(&fake, "appInfoLocalizations", "name", &json!("Other"));
    let desk =
        desk.with("name = \"Notes\"", "name = \"Other\"").with("name = \"Notizen\"", "name = \"Other\"");
    let asked = Client::new(fake).run(&desk, "submit", &mut no).asked;
    in_order(&asked, &["After approval", "In steps", "On the store it is called", "Texts and pictures"]);

    let desk = Desk::new();
    package(&desk, "a package");
    let fake = Fake::new();
    set(&fake, "betaGroups", "hasAccessToAllBuilds", &json!(true));
    set(&fake, "betaGroups", "publicLinkEnabled", &json!(true));
    let asked = Client::new(fake).run(&desk, "upload", &mut no).asked;
    in_order(&asked, &["public link: \"Friends\"", "uses up this build number", "wasn't checked"]);
}

/// Before each write of `store`, not only before the first.
#[test]
fn an_app_goes_live_before_any_write_of_store() {
    let desk = quiet()
        .with("price = \"0\"", "price = \"4.99\"")
        .with("third_party_content = false", "third_party_content = true");
    let mut whole = None;
    for n in 0_u32.. {
        let fake = filled(&quiet());
        set(&fake, "appStoreVersions", "appVersionState", &json!("PENDING_DEVELOPER_RELEASE"));
        let mut client = Client::new(fake);
        let count = AtomicU32::new(0);
        client.apple.before(move |r, fake| {
            // The moment after a write has arrived, and for the first one before anything is written.
            let at = count.load(Ordering::Relaxed);
            if r.method == "GET" && at == n && n > 0 {
                set(fake, "appStoreVersions", "appVersionState", &json!("READY_FOR_DISTRIBUTION"));
            }
            count.fetch_add(u32::from(r.method != "GET"), Ordering::Relaxed);
        });
        let writes = |c: &Client| c.apple.writes().len();
        let told = client.run(&desk, "store", &mut yes);
        if n == 0 {
            whole = Some(writes(&client));
            assert!(whole > Some(1), "{}", told.said);
            continue;
        }
        if Some(n as usize) == whole {
            break;
        }
        assert_eq!(writes(&client), n as usize, "{}", told.said);
        assert!(told.said.contains("Whether the app is on the App Store changed"), "{}", told.said);
    }
}

/// On the command line the code stands for what was said, and that the app isn't on the store was said too.
#[test]
fn a_code_from_before_the_app_went_live_is_good_no_more() {
    let desk = quiet().with("third_party_content = false", "third_party_content = true");
    let fake = filled(&quiet());
    set(&fake, "appStoreVersions", "appVersionState", &json!("PENDING_DEVELOPER_RELEASE"));
    let code = desk.run("store", &fake).ends(1, "").code_said();
    set(&fake, "appStoreVersions", "appVersionState", &json!("READY_FOR_DISTRIBUTION"));
    desk.store(&code, &fake).ends(1, "This app is on the App Store");
    assert_eq!(fake.writes(), Vec::<String>::new());
}

/// Whatever of the version before goes into the new one: a text in a language that the brief leaves alone, what App
/// Review is told, and a picture. The person changes it there while the question is open.
#[test]
fn nothing_is_made_from_a_version_that_changed_meanwhile() {
    type Do = fn(&Fake);
    let changes: [(&str, Do); 3] = [
        ("a text", |fake| {
            let mut store = fake.store.borrow_mut();
            let french = |t: &&mut asc::api::store::Thing| {
                t.kind == "appStoreVersionLocalizations" && t.app == OURS && t.text("locale") == "fr-FR"
            };
            let text = store.things.iter_mut().find(french).unwrap();
            text.attributes.insert("description".to_owned(), json!("Autre chose."));
        }),
        ("the notes", |fake| set(fake, "appStoreReviewDetails", "notes", &json!("Don't call."))),
        ("a picture", |fake| {
            let mut store = fake.store.borrow_mut();
            let at = store.things.iter().position(|t| t.kind == "appAssetLibraryPlacements" && t.app == OURS);
            store.things.remove(at.unwrap());
        }),
    ];
    let next = || {
        quiet()
            .with("version = \"1.1\"", "version = \"1.2\"")
            .with("leave = [", "leave = [\"build\", \"other_languages\", ")
            .with("build = \"57\"\n", "")
    };
    for (what, change) in changes {
        let fake = filled(&quiet());
        // 1.1 is out, with a language more than the brief has.
        set(&fake, "appStoreVersions", "appVersionState", &json!("READY_FOR_DISTRIBUTION"));
        set(&fake, "appInfos", "state", &json!("READY_FOR_DISTRIBUTION"));
        let version = crate::harness::version(&fake).id;
        let words = json!({ "locale": "fr-FR", "description": "Des notes.", "keywords": "notes", "whatsNew": null,
            "promotionalText": null, "supportUrl": null, "marketingUrl": null });
        let of = json!({ "appStoreVersion": asc::api::store::to("appStoreVersions", &version) });
        fake.store.borrow_mut().add(OURS, "appStoreVersionLocalizations", words, of);
        let mut client = Client::new(fake);
        let apple = client.apple.clone();
        let (mut once, mut changed) = (once(), false);
        let told = client.run(&next(), "fill", &mut |q| {
            // It happens once.
            if !std::mem::replace(&mut changed, true) {
                change(&apple.fake());
            }
            once(q)
        });
        assert!(!told.asked.is_empty(), "{what}: {}", told.said);
        assert_eq!(client.apple.writes(), Vec::<String>::new(), "{what}: {}", told.said);
        told.ends(4, "changed the version before");
    }
}

/// The same, right before the version is made: the last look was a moment ago.
#[test]
fn the_version_before_is_read_again_right_before_the_new_one() {
    let desk = quiet();
    let mut client = Client::new(apple());
    let seen = AtomicU32::new(0);
    client.apple.before(move |r, fake| {
        // Its texts are read for the plan, after the yes, and before the write.
        if r.method == "GET"
            && r.url.contains("/appStoreVersionLocalizations?")
            && seen.fetch_add(1, Ordering::Relaxed) == 2
        {
            set(fake, "appStoreVersionLocalizations", "description", &json!("Typed meanwhile."));
        }
    });
    let told = client.run(&desk, "fill", &mut yes).ends(2, "the version before changed");
    assert_eq!(client.apple.writes(), Vec::<String>::new(), "{}", told.said);
}

/// Each closed list takes its own values and no other, however much they look like a code.
#[test]
fn only_what_is_in_apples_lists_passes_the_check() {
    let said = |from: &str, to: &str| {
        let ran = quiet().with(from, to).run("check", &apple());
        (ran.code, ran.said)
    };
    for (question, answers) in AGE_EXTRA {
        for (answer, good) in answers.iter().map(|a| (*a, true)).chain([
            ("NOT-SENT", false),
            ("TEN_PLUS", false),
            ("https://example.com/age NOT SENT", false),
        ]) {
            let line = format!("[age_rating]\n{question} = \"{answer}\"");
            let (code, said) = said("[age_rating]", &line);
            assert_eq!(code == 0, good, "{line} {said}");
        }
        assert_ne!(said("[age_rating]", &format!("[age_rating]\n{question} = true")).0, 0);
    }
    assert_eq!(
        said("[age_rating]", "[age_rating]\ndeveloperAgeRatingInfoUrl = \"https://example.com/age\"").0,
        0
    );
    for code in ["none-yet", "safe", "en", "EN-US", "de-AT"] {
        assert_ne!(said("[language.de-DE]", &format!("[language.{code}]")).0, 0, "{code}");
    }
    for code in LANGUAGES.iter().filter(|c| **c != "en-US") {
        let desk = quiet();
        let path = desk.dir.join("brief.toml");
        let brief = fs::read_to_string(&path).unwrap();
        fs::write(&path, brief.replace("language.de-DE", &format!("language.{code}"))).unwrap();
        desk.run("check", &apple()).ends(0, "complete");
    }
}

/// The same for what Apple has: somebody may have written it there.
#[test]
fn an_answer_at_apple_that_is_in_no_list_stands_in_quotes() {
    let desk = quiet().with("[age_rating]", "[age_rating]\nkidsAgeBand = \"NINE_TO_ELEVEN\"");
    let fake = filled(&quiet());
    set(&fake, "ageRatingDeclarations", "kidsAgeBand", &json!("NOTHING.-THIS-IS-A-TEST"));
    let asked = Client::new(fake).run(&desk, "fill", &mut no).asked.concat();
    assert!(asked.contains("until now \"NOTHING.-THIS-IS-A-TEST\""), "{asked}");
}

/// A country that Apple doesn't have, in every place of the store.
#[test]
fn a_country_that_apple_doesnt_have_stands_in_no_question() {
    for (from, to) in [
        ("base = \"USA\"", "base = \"NOT\""),
        ("countries = \"ALL\"", "countries = [\"USA\", \"NOT\"]"),
        ("countries = \"ALL\"", "countries = \"ALL\"\nexcept = [\"NOT\"]"),
    ] {
        let desk = quiet().with("price = \"0\"", "price = \"4.99\"");
        let desk = desk.with(from, to);
        let told = Client::new(apple()).run(&desk, "store", &mut yes);
        assert_eq!(told.asked, Vec::<String>::new(), "{to}");
    }
}

/// A secret that is a word of this tool's own leaves no hole in any question, and is hidden in a name all the same.
#[test]
fn a_secret_is_hidden_in_names_and_nowhere_else() {
    let desk = Desk::new();
    package(&desk, "a package");
    let names = |fake: Fake| {
        set(&fake, "apps", "name", &json!("Notes version"));
        fake
    };
    let paid = Desk::new().with("price = \"0\"", "price = \"4.99\"");
    for (command, desk, fake) in [
        ("fill", &desk, apple()),
        ("submit", &desk, filled(&desk)),
        ("store", &paid, apple()),
        ("upload", &desk, Fake::new()),
    ] {
        // `submit` compares the account too, so the one that is there stays, and this is a secret beside it.
        let mut client = Client::with(names(fake), &[("OTHER_KEY", "version"), ("ONE_KEY", "store")]);
        let asked = client.run(desk, command, &mut no).asked.concat();
        assert!(asked.contains("\"Notes (hidden)\""), "{command}: {asked}");
        assert!(!asked.contains("[hidden]"), "{command}: {asked}");
        assert!(!asked.replace("Notes (hidden)", "").contains("hidden"), "{command}: {asked}");
    }
}

/// What a group is, changes while the package is on its way: only what lets somebody more in stops it.
#[test]
fn only_a_wider_circle_stops_the_upload() {
    for (open, then, goes) in [(false, true, false), (true, false, true), (true, true, true)] {
        let desk = Desk::new();
        package(&desk, "a package");
        let fake = Fake::new();
        set(&fake, "betaGroups", "hasAccessToAllBuilds", &json!(true));
        set(&fake, "betaGroups", "publicLinkEnabled", &json!(open));
        let mut client = Client::new(fake);
        client.apple.before(move |r, fake| {
            if r.method == "POST" && r.url.ends_with("/v1/buildUploadFiles") {
                set(fake, "betaGroups", "publicLinkEnabled", &json!(then));
            }
        });
        let told = client.run(&desk, "upload", &mut yes);
        let sent = client.apple.writes().iter().any(|w| w.starts_with("PATCH /v1/buildUploadFiles/"));
        assert_eq!(sent, goes, "{open} {then}: {}", told.said);
        assert!(goes || told.said.contains("Friends") && told.said.contains("Ends with 1."), "{}", told.said);
        // Run again, it asks anew, and then goes on with the place that is there.
        if !goes {
            client.apple.before(|_, _| {});
            let told = client.run(&desk, "upload", &mut yes).ends(0, "It was uploaded now");
            assert!(
                told.asked.concat().contains("anyone with their public link: \"Friends\""),
                "{:?}",
                told.asked
            );
        }
    }
}

/// Opened while the question is there: then nothing is sent at all, not even the beginning.
#[test]
fn a_group_opened_during_the_question_stops_the_upload_before_it_begins() {
    let desk = Desk::new();
    package(&desk, "a package");
    let mut client = Client::new(Fake::new());
    let apple = client.apple.clone();
    let told = client.run(&desk, "upload", &mut |q| {
        set(&apple.fake(), "betaGroups", "hasAccessToAllBuilds", &json!(true));
        yes(q)
    });
    assert_eq!(client.apple.writes(), Vec::<String>::new(), "{}", told.said);
    told.ends(1, "\"Friends\"");
}
