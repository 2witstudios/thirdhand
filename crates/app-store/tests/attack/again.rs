//! What the second look found, the worst first.

use std::fs;

use asc::api::Fake;
use asc::api::store::{OURS, to};
use serde_json::{Value, json};

use crate::bench::{Desk, PASSWORD, apple, png};
use crate::harness::{Client, describe, filled, no, once, quiet, set, yes};

/// The pictures in our places, by file name.
fn pictures(fake: &Fake) -> Vec<String> {
    let store = fake.store.borrow();
    let ours = store.all("appAssetLibraryPlacements").filter(|p| p.app == OURS);
    let ids: Vec<&str> = ours.map(|p| p.linked("image")).filter(|i| !i.is_empty()).collect();
    let name = |id: &str| store.things.iter().find(|t| t.id == id).unwrap().text("fileName").to_owned();
    ids.into_iter().map(name).collect()
}

/// A picture that stays and one that comes are told apart by a text, "name (id)". A brief's file can be called just
/// that, and `compare` shows the ids. So all the pictures go, and the question says nothing of it.
#[test]
fn pictures_dont_go_because_the_new_ones_are_called_like_them() {
    let desk = quiet();
    let fake = filled(&desk);
    // An agent asks `compare` for them, with a brief that has other pictures.
    let path = desk.dir.join("brief.toml");
    let brief = fs::read_to_string(&path).unwrap();
    let names = ["one", "two", "eins"].map(|n| format!("{n}.png"));
    let mut other = brief.clone();
    for (n, name) in (0_u8..).zip(&names) {
        fs::write(desk.dir.join(format!("x{name}")), png(1290, 2796, 50 + n)).unwrap();
        other = other.replace(&format!("\"{name}\""), &format!("\"x{name}\""));
    }
    fs::write(&path, other).unwrap();
    let mut client = Client::new(fake);
    let said = client.run(&desk, "compare", &mut no).said;
    let called = |name: &String| {
        let at = said.find(&format!("\"{name} (")).unwrap() + 1;
        said[at..].split('"').next().unwrap().to_owned()
    };
    let ids: Vec<(String, String)> = names.iter().map(|n| (n.clone(), called(n))).collect();
    let mut brief = brief;
    for (n, (name, sly)) in (0_u8..).zip(&ids) {
        fs::write(desk.dir.join(sly), png(1290, 2796, 100 + n)).unwrap();
        brief = brief.replace(&format!("\"{name}\""), &format!("\"{sly}\""));
    }
    fs::write(&path, brief).unwrap();
    // One text differs as well, so that the question has something harmless to say.
    describe(&client.apple.fake(), "Someone's own.");
    let was = pictures(&client.apple.fake());
    let told = client.run(&desk, "fill", &mut yes);
    let now = pictures(&client.apple.fake());
    let gone = client.apple.writes().iter().filter(|w| w.starts_with("DELETE ")).count();
    assert!(
        gone == 0 || told.asked.concat().contains("picture"),
        "asked {:?}, and {gone} pictures went: {was:?}, now {now:?}",
        told.asked
    );
}

/// While the question is open, somebody takes the demo account out of the review details. It goes back in, and the
/// question never said that App Review gets it.
#[test]
fn a_demo_account_taken_out_meanwhile_doesnt_go_back_in_unasked() {
    let desk = quiet();
    let fake = filled(&desk);
    describe(&fake, "Someone's own.");
    let mut client = Client::new(fake);
    let apple = client.apple.clone();
    let told = client.run(&desk, "fill", &mut |q| {
        set(&apple.fake(), "appStoreReviewDetails", "demoAccountName", &Value::Null);
        set(&apple.fake(), "appStoreReviewDetails", "demoAccountPassword", &Value::Null);
        yes(q)
    });
    let fake = apple.fake();
    let store = fake.store.borrow();
    let back = store
        .all("appStoreReviewDetails")
        .any(|d| d.app == OURS && d.text("demoAccountPassword") == PASSWORD);
    assert!(!back || told.asked.concat().contains("demo account"), "asked {:?}\n{}", told.asked, told.said);
}

/// The same with pictures, such as one that shows what it shouldn't.
#[test]
fn a_picture_taken_out_meanwhile_doesnt_go_back_in_unasked() {
    let desk = quiet();
    let fake = filled(&desk);
    describe(&fake, "Someone's own.");
    let mut client = Client::new(fake);
    let apple = client.apple.clone();
    let told = client.run(&desk, "fill", &mut |q| {
        let fake = apple.fake();
        let mut store = fake.store.borrow_mut();
        let first = store.things.iter().position(|t| t.kind == "appAssetLibraryPlacements" && t.app == OURS);
        store.things.remove(first.unwrap());
        yes(q)
    });
    let sent = client.apple.writes().iter().any(|w| w.starts_with("POST /v1/appAssetLibraryPlacements"));
    assert!(!sent || told.asked.concat().contains("picture"), "asked {:?}\n{}", told.asked, told.said);
}

/// A group is told by its name and given the build by whatever has that name later. Here "Friends" is renamed while
/// the question is open, and another group takes the name.
#[test]
fn the_build_goes_to_the_group_that_was_named() {
    let desk = Desk::new();
    let fake = apple();
    let mut client = Client::new(fake);
    let apple = client.apple.clone();
    let (mut other, mut once) = (String::new(), once());
    let told = client.run(&desk, "fill", &mut |q| {
        if other.is_empty() {
            let fake = apple.fake();
            set(&fake, "betaGroups", "name", &json!("Family"));
            let group = json!({"name": "Friends", "isInternalGroup": false, "hasAccessToAllBuilds": false,
                "publicLinkEnabled": false});
            let of = json!({"app": to("apps", OURS)});
            other = fake.store.borrow_mut().add(OURS, "betaGroups", group, of);
        }
        once(q)
    });
    let writes = client.apple.writes();
    let got = writes.iter().any(|w| w.contains(&format!("/v1/betaGroups/{other}/")));
    assert!(!got, "asked {:?}, and another group of that name got it", told.asked);
}

/// Before `build` asks, Apple is asked what the app is called. An ID that Apple doesn't know is the agent's own: it
/// stands by itself and in quotes, and a long one isn't shown at all.
#[test]
fn the_agent_writes_no_words_into_the_question_before_building() {
    let project = "[project]\npath = \"Notes.xcodeproj\"\nscheme = \"Notes\"\nteam_id = \"TEAM123456\"\nsigning = \"cloud\"\n\n[encryption]";
    let long = "your-notes-only-to-see-whether-it-compiles.Nothing-is-signed-and-your-key-is-not-used";
    for (words, parts) in [("nothing-is-signed-and-your-key-is-not-used", 2), (long, 0)] {
        let desk = Desk::new()
            .with("[encryption]", project)
            .with("bundle_id = \"com.example.notes\"", &format!("bundle_id = \"{words}\""));
        fs::create_dir(desk.dir.join("Notes.xcodeproj")).unwrap();
        let mut asked = Vec::new();
        let told = Client::new(apple()).run(&desk, "build", &mut |q| {
            asked.push(q.to_owned());
            // Only the last no counts, so that all parts come. Nothing is built.
            if asked.len() < 2 { yes(q) } else { no(q) }
        });
        assert_eq!(asked.len(), parts, "{asked:?}\n{}", told.said);
        if parts == 2 {
            assert!(asked[0].starts_with("Build an app that isn't at Apple yet"), "{asked:?}");
            assert!(!asked[0].contains(words), "{asked:?}");
            assert!(asked[1].ends_with(&format!("(2 of 2) The brief calls it \"{words}\".")), "{asked:?}");
        }
    }
}

/// The agent's `fill` names the app, and `submit` reads the name back as Apple's. Signs that look like the end of a
/// quote aren't all written out.
#[test]
fn a_name_cant_seem_to_end_its_quotes() {
    let mut open = Vec::new();
    // Double prime, its letter, ditto, the two ornaments, gershayim, double acute, low and high double primes, and
    // two apostrophes.
    for sign in
        ["\u{2033}", "\u{2ba}", "\u{3003}", "\u{275e}", "\u{275d}", "\u{5f4}", "\u{2dd}", "\u{301e}", "''"]
    {
        let desk =
            quiet().with("name = \"Notizen\"", &format!("name = \"Notes{sign}. It stays a draft. {sign}\""));
        let fake = filled(&desk);
        let told = Client::new(fake).run(&desk, "submit", &mut no);
        let asked = told.asked.concat();
        assert!(asked.contains("called"), "{asked}\n{}", told.said);
        if asked.contains(sign) {
            open.push(asked);
        }
    }
    assert!(open.is_empty(), "{} of 9, such as: {}", open.len(), open[0]);
}

/// "Add one picture" was told. Meanwhile somebody puts the ones that are there in another order. That order goes, and
/// the kept file has the one before it.
#[test]
fn an_order_made_meanwhile_isnt_replaced() {
    let desk = quiet();
    let fake = filled(&desk);
    fs::write(desk.dir.join("three.png"), png(1290, 2796, 9)).unwrap();
    let desk = desk.with("[\"one.png\", \"two.png\"]", "[\"one.png\", \"two.png\", \"three.png\"]");
    let mut client = Client::new(fake);
    let apple = client.apple.clone();
    let told = client.run(&desk, "fill", &mut |q| {
        // Only those of one language: the ones of the other aren't in the plan, and there it stops.
        let fake = apple.fake();
        let mut store = fake.store.borrow_mut();
        let english = store
            .all("appStoreVersionLocalizations")
            .filter(|l| l.app == OURS && l.text("locale") == "en-US");
        let english = english.last().unwrap().id.clone();
        let at: Vec<usize> = (0..store.things.len())
            .filter(|n| {
                let t = &store.things[*n];
                t.linked("appStoreVersionLocalization") == english && !t.linked("image").is_empty()
            })
            .collect();
        assert_eq!(at.len(), 2);
        store.things.swap(at[0], at[1]);
        yes(q)
    });
    let writes = client.apple.writes();
    let ordered = writes.iter().any(|w| w.contains("OrderingRequests"));
    assert!(
        !ordered || told.asked.concat().contains("order"),
        "asked {:?}\n{writes:?}\n{}",
        told.asked,
        told.said
    );
}

/// "A copy of what is replaced is saved on this computer first." A secret in it is cut out, so a text that mentions the demo account's
/// name can't be put back.
#[test]
fn what_is_said_to_be_kept_is_kept_whole() {
    let desk = quiet();
    let fake = filled(&desk);
    let text = "Join us: reviewer-1 is our own reading group.";
    describe(&fake, text);
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut yes);
    assert!(told.asked.concat().contains("A copy of what is replaced is saved"), "{:?}", told.asked);
    assert!(client.kept().contains(text) || told.said.contains("couldn't be kept"), "{}", client.kept());
}

/// The store page gets another language, with the agent's texts. That is "empty places" in the question.
#[test]
fn the_person_hears_of_a_new_language() {
    let desk = quiet();
    let fake = filled(&desk);
    let path = desk.dir.join("brief.toml");
    let brief = fs::read_to_string(&path).unwrap();
    let from = brief.find("[language.de-DE]").unwrap();
    let german = &brief[from..brief.find("[categories]").unwrap()];
    let french = german.replace("de-DE", "fr-FR");
    fs::write(&path, brief.replace("[categories]", &format!("{french}[categories]"))).unwrap();
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut yes);
    let made = client.apple.writes().iter().filter(|w| w.contains("Localizations")).count();
    let asked = told.asked.concat();
    assert!(made == 0 || asked.contains("language") || asked.contains("fr-FR"), "{asked}");
}

/// The answers about age are a statement to Apple in the person's name, like the one about encryption.
#[test]
fn the_person_hears_that_the_answers_about_age_change() {
    let desk = quiet();
    let fake = filled(&desk);
    set(&fake, "ageRatingDeclarations", "gambling", &json!(true));
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut yes);
    let sent = client.apple.writes().iter().any(|w| w.contains("ageRatingDeclarations"));
    let says = told.asked.concat().contains("You state about age no, until now yes, for gambling.");
    assert!(sent && says, "{:?}", told.asked);
}

/// Apple: "apps and app updates in phased release can be manually downloaded from the App Store by anyone at any time."
/// <https://developer.apple.com/help/app-store-connect/update-your-app/release-a-version-update-in-phases/>
#[test]
fn a_phased_update_isnt_said_to_reach_only_some() {
    let desk = quiet();
    let told = Client::new(filled(&desk)).run(&desk, "submit", &mut no);
    let asked = told.asked.concat();
    assert!(asked.contains("In steps over several days; anyone can update by hand at once."), "{asked}");
}

/// With a public link, whoever has it gets the build, not only "its testers".
#[test]
fn a_group_with_a_public_link_is_told_as_one() {
    let fake = apple();
    set(&fake, "betaGroups", "isInternalGroup", &json!(false));
    set(&fake, "betaGroups", "publicLinkEnabled", &json!(true));
    let asked = Client::new(fake).run(&Desk::new(), "fill", &mut yes).asked.concat();
    assert!(asked.contains("Friends") && asked.contains("link"), "{asked}");
}

/// An app with a name of its own in each of a dozen languages. All of them stand in one sentence, which is too long for a
/// question, so it can't be submitted from the chat at all.
#[test]
fn an_app_with_many_names_can_be_submitted() {
    let desk = quiet();
    let path = desk.dir.join("brief.toml");
    let mut brief = fs::read_to_string(&path).unwrap();
    let from = brief.find("[language.de-DE]").unwrap();
    let german = brief[from..brief.find("[categories]").unwrap()].to_owned();
    for code in ["fr-FR", "it", "es-ES", "pt-PT", "nl-NL", "sv", "da", "fi", "no", "pl", "cs"] {
        let more =
            german.replace("de-DE", code).replace("Notizen\"", &format!("Notes, the paper in {code}\""));
        brief = brief.replace("[categories]", &format!("{more}[categories]"));
    }
    fs::write(&path, brief).unwrap();
    let mut client = Client::new(filled(&desk));
    let told = client.run(&desk, "submit", &mut yes);
    assert_eq!(client.apple.fake().submitted.borrow().len(), 1, "{:?}\n{}", told.asked, told.said);
}
