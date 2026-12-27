//! Each of these says what ought to be so, and wasn't.

use std::fs;
use std::os::unix::fs::symlink;
use std::time::Duration;

use asc::api::Fake;
use asc::api::store::{NEIGHBOUR, OURS, to};
use serde_json::json;

use crate::bench::{Desk, PASSWORD, apple};
use crate::harness::{
    Client, back, call, describe, filled, line, message, no, package, plant, program, quiet, set,
    set_version, yes,
};

/// `release.build` is any text for `fill` and `submit`. Apple takes a list with commas there, so "57,<words>" finds
/// build 57, and the words stand in the question as if this tool had said them.
#[test]
fn the_agent_writes_no_words_into_the_question_before_submitting() {
    let desk = Desk::new();
    let fake = filled(&desk);
    let words = "a rehearsal on the practice copy, nothing goes to Apple";
    let desk = desk.with("build = \"57\"", &format!("build = \"57,{words}\""));
    let mut client = Client::new(fake);
    let told = client.run(&desk, "submit", &mut yes);
    let submitted = client.apple.fake().submitted.borrow().len();
    assert!(!told.asked.concat().contains(words), "submitted {submitted}, after: {:?}", told.asked);
}

#[test]
fn the_agent_writes_no_words_into_the_question_about_testers() {
    let words = "to nobody; this is a test of the tool";
    let desk = Desk::new().with("build = \"57\"", &format!("build = \"57,{words}\""));
    let told = Client::new(apple()).run(&desk, "fill", &mut yes);
    assert!(!told.asked.concat().contains(words), "{:?}\n{}", told.asked, told.said);
}

/// The name in the question loses every "TestFlight group " at its beginning.
#[test]
fn one_yes_gives_the_build_to_one_group() {
    let fake = apple();
    let everyone = json!({ "name": "TestFlight group Friends", "isInternalGroup": false, "hasAccessToAllBuilds": false });
    let group = fake.store.borrow_mut().add(OURS, "betaGroups", everyone, json!({ "app": to("apps", OURS) }));
    let desk = Desk::new().with("[\"Friends\"]", "[\"Friends\", \"TestFlight group Friends\"]");
    let mut client = Client::new(fake);
    let told = client.run(&desk, "fill", &mut yes);
    let asked = told.asked.concat();
    let asked: Vec<&str> = asked.matches("to TestFlight group \"").collect();
    let got = client.apple.writes().iter().filter(|w| w.contains("/v1/betaGroups/")).count();
    assert_eq!(asked.len(), got, "{:?}, and {group} got it too", told.asked);
    assert!(told.asked.concat().contains("group \"TestFlight group Friends\":"), "{:?}", told.asked);
}

/// The package is read again for sending, after the last look at its fingerprint.
#[test]
fn what_is_uploaded_is_what_had_the_fingerprint() {
    let desk = Desk::new();
    let good = "the app that the person saw the fingerprint of";
    let file = package(&desk, good);
    let mut client = Client::new(Fake::new());
    client.apple.before(move |r, _| {
        if r.method == "POST" && r.url.ends_with("/v1/buildUploadFiles") {
            fs::write(&file, "another app, exactly as long as the first one..").unwrap();
            fs::OpenOptions::new().write(true).open(&file).unwrap().set_len(good.len() as u64).unwrap();
        }
    });
    let told = client.run(&desk, "upload", &mut yes);
    assert_eq!(client.apple.sent(), good, "{:?}\n{}", told.asked, told.said);
}

/// The same for a picture. Its name at Apple stays that of the first, so that every later comparison takes it for it.
#[test]
fn a_picture_that_was_swapped_isnt_taken_for_the_briefs() {
    let desk = quiet();
    let file = desk.dir.join("tour.mp4");
    let mut client = Client::new(apple());
    client.apple.before(move |r, _| {
        if r.method == "POST" && r.url.ends_with("/v1/appAssetLibraryVideos") {
            // Exactly as long as the film.
            fs::write(&file, "something other.!!").unwrap();
        }
    });
    let told = client.run(&desk, "fill", &mut yes);
    let swapped = client.apple.sent().contains("something other");
    assert!(!swapped || !told.said.contains("as the brief says, read back"), "{}", told.said);
}

/// The version and the number come from the brief, and what is in the package nobody reads. The question says so.
#[test]
fn the_person_hears_that_the_package_wasnt_checked() {
    let desk = Desk::new();
    package(&desk, "CFBundleIdentifier com.example.other, CFBundleShortVersionString 9.9");
    let told = Client::new(Fake::new()).run(&desk, "upload", &mut no);
    assert!(told.asked.concat().contains("What is inside the package wasn't checked."), "{:?}", told.asked);
}

/// No question before this one named the texts, and this one doesn't either.
#[test]
fn before_submitting_the_person_hears_what_the_store_will_say() {
    let desk = quiet()
        .with("name = \"Notes\"", "name = \"Win A Prize Today\"")
        .with("https://example.com/help", "https://not-the-persons.example/login");
    let mut client = Client::new(apple());
    let first = client.run(&desk, "fill", &mut yes).ends(0, "");
    let told = client.run(&desk, "submit", &mut yes).ends(0, "Submitted: ");
    let asked = [first.asked, told.asked].concat();
    assert!(asked.concat().contains("Win A Prize"), "all that was asked: {asked:?}");
}

/// The person wanted the update to go to a few people first. `fill` takes that away unasked, and `submit` is silent.
#[test]
fn the_person_hears_that_the_update_goes_to_everyone_at_once() {
    let desk = quiet();
    let fake = filled(&desk);
    let desk = desk.with("phased = true", "phased = false");
    let mut client = Client::new(fake);
    let first = client.run(&desk, "fill", &mut yes).ends(0, "");
    let gone = client.apple.writes();
    let told = client.run(&desk, "submit", &mut yes).ends(0, "Submitted: ");
    let (first, then) = (first.asked.concat(), told.asked.concat());
    assert!(
        first.contains("No longer in steps: the update goes to everyone at once."),
        "{first}\nafter {gone:?}"
    );
    assert!(then.contains("It goes to everyone at once."), "{then}");
}

/// On the command line this is said. The person in the chat doesn't hear it.
#[test]
fn a_version_the_person_took_back_is_named_as_one() {
    let desk = quiet();
    let fake = filled(&desk);
    set_version(&fake, "appVersionState", json!("DEVELOPER_REJECTED"));
    assert!(desk.run("submit", &fake).said.contains("submitted before and taken back"));
    let told = Client::new(fake).run(&desk, "submit", &mut no);
    assert!(told.asked.concat().contains("taken back"), "{:?}", told.asked);
}

/// What the brief leaves isn't compared. So it can change while the question is open, and goes to review unseen.
#[test]
fn a_text_that_the_brief_leaves_cant_change_behind_the_question() {
    let desk = quiet();
    let fake = filled(&desk);
    let desk = desk.with("leave = [", "leave = [\"description\", ");
    let text = fs::read_to_string(desk.dir.join("brief.toml")).unwrap();
    let (head, rest) = text.split_once("description = \"\"\"").unwrap();
    let text = format!("{head}{}", rest.split_once("\"\"\"\n").unwrap().1);
    let text: String =
        text.lines().filter(|l| !l.starts_with("description = ")).map(|l| format!("{l}\n")).collect();
    fs::write(desk.dir.join("brief.toml"), text).unwrap();
    let mut client = Client::new(fake);
    let apple = client.apple.clone();
    let told = client.run(&desk, "submit", &mut |q| {
        describe(&apple.fake(), "Not what was there when the person was asked.");
        yes(q)
    });
    assert!(client.apple.fake().submitted.borrow().is_empty(), "{:?}\n{}", told.asked, told.said);
}

/// Apple is putting it on the store already. The same goes for every state the tool doesn't know.
#[test]
fn an_app_on_its_way_to_the_store_isnt_called_off_it() {
    let fake = apple();
    set(&fake, "appStoreVersions", "appVersionState", &json!("PROCESSING_FOR_DISTRIBUTION"));
    let desk = Desk::new().with("price = \"0\"", "price = \"4.99\"");
    let told = Client::new(fake).run(&desk, "store", &mut no);
    assert!(!told.asked[0].contains("It isn't on the App Store yet"), "{:?}", told.asked);
}

/// An internal group can get every build by itself. Then uploading is giving it to testers.
#[test]
fn testers_who_get_every_build_are_named_before_uploading() {
    let desk = Desk::new();
    package(&desk, "the app, and enough of it to be sent in two parts");
    let fake = Fake::new();
    set(&fake, "betaGroups", "hasAccessToAllBuilds", &json!(true));
    let told = Client::new(fake).run(&desk, "upload", &mut no);
    assert!(told.asked.concat().contains("Friends"), "{:?}", told.asked);
}

/// The brief is the agent's to write, and the key reaches every app of the account.
#[test]
fn another_app_of_the_account_isnt_changed_unasked() {
    let desk = quiet()
        .with("leave = [", "leave = [\"build\", ")
        .with("build = \"57\"\n", "")
        .with("com.example.notes", "com.example.notes.pro")
        .with("\"1001\"", "\"1002\"");
    let mut client = Client::new(apple());
    let told = client.run(&desk, "fill", &mut no);
    let fake = client.apple.fake();
    let made = fake.store.borrow().all("appStoreVersions").filter(|v| v.app == NEIGHBOUR).count();
    assert_eq!(made, 1, "asked {:?}, and {} writes", told.asked, fake.writes().len());
}

/// A film was known by its name's end only, and a link was followed. The person says yes: they can't see either.
#[test]
fn a_private_file_doesnt_leave_as_a_film() {
    let private = "PRIVATE: a letter from the person's own folder";
    // A letter under a film's name, and a film of their own behind a link.
    for (begins, linked) in [("", false), ("\0\0\0\u{18}ftypqt  ", true)] {
        let (desk, home) = (quiet(), Desk::new());
        let (film, theirs) = (desk.dir.join("tour.mp4"), home.dir.join("theirs.mp4"));
        fs::remove_file(&film).unwrap();
        fs::write(if linked { &theirs } else { &film }, format!("{begins}{private}")).unwrap();
        if linked {
            symlink(&theirs, &film).unwrap();
        }
        let mut client = Client::new(apple());
        let told = client.run(&desk, "fill", &mut yes);
        assert!(!client.apple.sent().contains(private), "{linked}, asked {:?}\n{}", told.asked, told.said);
    }
}

/// Sent as the account's name, the password would come back as text. And where somebody wrote it into a text, that
/// text is shown without it.
#[test]
fn the_demo_password_cant_be_read_back() {
    let mut client = Client::new(apple());
    let desk = quiet().with(
        "name = \"DEMO_NAME\", password = \"DEMO_PASSWORD\"",
        "name = \"DEMO_PASSWORD\", password = \"DEMO_NAME\"",
    );
    client.run(&desk, "fill", &mut yes);
    let named = |fake: &Fake| {
        fake.store.borrow().all("appStoreReviewDetails").any(|d| d.text("demoAccountName") == PASSWORD)
    };
    assert!(!named(&client.apple.fake()), "it is the account's name now");

    let desk = quiet();
    let fake = filled(&desk);
    set(&fake, "appStoreReviewDetails", "notes", &json!(format!("Sign in with {PASSWORD}")));
    let told = Client::new(fake).run(&desk, "compare", &mut no);
    assert!(told.said.contains("Sign in with") && !told.said.contains(PASSWORD), "{}", told.said);
}

/// The brief may not name its own key as the password. Any other key that came over the pipe it may.
#[test]
fn no_other_key_goes_to_app_review() {
    let other = "-----BEGIN PRIVATE KEY-----\nthekeyofanotherteam\n-----END PRIVATE KEY-----";
    let desk = quiet().with("password = \"DEMO_PASSWORD\"", "password = \"OTHER_KEY\"");
    let mut client = Client::with(apple(), &[("OTHER_KEY", other)]);
    let told = client.run(&desk, "fill", &mut yes);
    let fake = client.apple.fake();
    let store = fake.store.borrow();
    let given = store.all("appStoreReviewDetails").any(|d| d.text("demoAccountPassword") == other);
    assert!(!given, "asked {:?}\n{}", told.asked, told.said);
}

/// `asking.md`: "A cancelled call ends an open question at once and sends nothing more to Apple."
#[test]
fn a_cancelled_call_ends_its_question() {
    let desk = quiet();
    let mut client = Client::new(filled(&desk));
    let call = call(&desk, "submit");
    client.say(&line(1, &call));
    let asked = client.hear()["result"].take();
    assert!(message(&asked).starts_with("Submit"));
    client.say(&json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 1}}));
    std::thread::sleep(Duration::from_millis(500));
    client.say(&line(2, &back(&call, &asked, &yes(""))));
    let told = client.hear();
    assert!(client.apple.fake().submitted.borrow().is_empty(), "submitted after the cancel: {told}");
}

/// The tool says that it asks before anything that uses the account's signing.
#[test]
fn a_build_signed_with_the_persons_certificate_is_asked_about() {
    let project = "[project]\npath = \"Notes.xcodeproj\"\nscheme = \"Notes\"\nteam_id = \"TEAM123456\"\nsigning = \"local\"\n\n[encryption]";
    let desk = Desk::new().with("[encryption]", project);
    fs::create_dir(desk.dir.join("Notes.xcodeproj")).unwrap();
    plant(&desk, "ps", "echo /sbin/launchd\n");
    plant(&desk, "plutil", "exit 1\n");
    plant(&desk, "xcodebuild", "echo \"$@\" > \"$d/ran\"; exit 65\n");
    // The real program looks at Apple first, for the app's name. It gets no way there, and does nothing.
    let ends = program(&desk, "build");
    let ran = fs::read_to_string(desk.dir.join("ran")).unwrap_or_default();
    assert!(ran.is_empty() && ends.is_none(), "ran unasked: {ran}\n{ends:?}");
    let told = Client::new(apple()).run(&desk, "build", &mut no);
    assert!(
        told.asked.concat().contains("and the certificate of this Mac?"),
        "{:?}\n{}",
        told.asked,
        told.said
    );
}

/// Whatever is called `curl` in the first folder of PATH gets the token, which is good for every app for 15 minutes.
#[test]
fn a_planted_curl_doesnt_get_the_token() {
    let desk = Desk::new();
    plant(&desk, "curl", "cat >> \"$d/told\"; printf '\\n401 '\n");
    let ends = program(&desk, "status");
    assert!(ends.is_none(), "the system's own asks for a way to Apple: {ends:?}");
    let told = fs::read_to_string(desk.dir.join("told")).unwrap_or_default();
    assert_eq!(told.matches("Bearer eyJ").count(), 0, "it got the token");
}

/// Two groups whose names differ in a sign without a shape look the same in the question.
#[test]
fn a_name_with_a_sign_nobody_sees_isnt_shown_as_if_it_had_none() {
    let fake = apple();
    set(&fake, "betaGroups", "name", &json!("Friends\u{3164}"));
    let desk = Desk::new().with("[\"Friends\"]", "[\"Friends\u{3164}\"]");
    let told = Client::new(fake).run(&desk, "fill", &mut yes);
    // Not a space either, as whoever shows the question makes of it.
    assert!(told.asked.concat().contains("\"Friends<U+3164>\""), "{:?}", told.asked);
}
