//! The last look: the rules of the third one again, with other cases than those they were made from.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use asc::api::Fake;
use asc::api::store::{OURS, Thing};
use serde_json::json;

use crate::bench::{Desk, apple};
use crate::harness::{Client, filled, no, package, quiet, set, yes};

fn paid() -> Desk {
    quiet()
        .with("price = \"0\"", "price = \"4.99\"")
        .with("third_party_content = false", "third_party_content = true")
}

/// Runs a command to which every answer is yes, with something that happens right before the read with this number,
/// counted from the first yes. Gives what was written before that moment and in all, and nothing if it never came.
fn at(
    desk: &Desk,
    fake: Fake,
    command: &str,
    n: usize,
    then: fn(&Fake),
) -> Option<(Vec<String>, Vec<String>, String)> {
    let mut client = Client::new(fake);
    let apple = client.apple.clone();
    let before = Arc::new(Mutex::new(None::<Vec<String>>));
    let mut open = false;
    let told = client.run(desk, command, &mut |q| {
        if !open {
            open = true;
            let (count, before) = (AtomicUsize::new(0), Arc::clone(&before));
            apple.before(move |r, fake| {
                if r.method == "GET" && count.fetch_add(1, Ordering::Relaxed) == n {
                    *before.lock().unwrap() = Some(fake.writes());
                    then(fake);
                }
            });
        }
        yes(q)
    });
    let before = before.lock().unwrap().take()?;
    Some((before, client.apple.writes(), told.said))
}

/// A no to any part, not only to the first or the last, and nothing has been written until then or is after it.
#[test]
fn a_no_to_any_part_leaves_everything_as_it_was() {
    let desk = Desk::new();
    package(&desk, "a package");
    let many = || {
        let fake = Fake::new();
        for n in 0..12 {
            let name = format!("Group {n} {}", "with a long name ".repeat(4));
            let group = json!({ "name": name, "isInternalGroup": false, "hasAccessToAllBuilds": true,
                "publicLinkEnabled": n % 2 == 0 });
            let app = json!({ "app": asc::api::store::to("apps", OURS) });
            fake.store.borrow_mut().add(OURS, "betaGroups", group, app);
        }
        fake
    };
    let store = paid();
    let ready = || filled(&desk);
    let cases: [(&str, &Desk, &dyn Fn() -> Fake); 4] = [
        ("fill", &desk, &apple),
        ("store", &store, &apple),
        ("submit", &desk, &ready),
        ("upload", &desk, &many),
    ];
    for (command, desk, fake) in cases {
        let all = Client::new(fake()).run(desk, command, &mut no).asked[0].clone();
        let number = |rest: &str| rest.split(')').next().unwrap().parse::<usize>().unwrap();
        let all = all.split("(1 of ").nth(1).map_or(1, number);
        assert!(all > 1 || ["store", "submit"].contains(&command), "{command}");
        for part in 1..=all {
            let mut client = Client::new(fake());
            let wire = client.apple.clone();
            let told = client.run(desk, command, &mut |q| {
                assert_eq!(wire.writes(), Vec::<String>::new(), "{command} {q}");
                if all == 1 || q.contains(&format!("({part} of {all})")) { no(q) } else { yes(q) }
            });
            assert_eq!(told.asked.len(), part, "{command}: {:?}", told.asked);
            assert_eq!(client.apple.writes(), Vec::<String>::new(), "{command} {part}");
            assert_eq!(client.kept(), "", "{command} {part}");
            told.ends(4, "didn't allow it");
        }
    }
}

/// No upper limit: a hundred parts and more are asked too, each of a length that a chat takes.
#[test]
fn more_than_ninety_nine_parts_are_asked() {
    let desk = Desk::new();
    package(&desk, "a package");
    let fake = Fake::new();
    for n in 0..150 {
        let name = format!("{n:03}{}", "x".repeat(87));
        let group = json!({ "name": name, "isInternalGroup": false, "hasAccessToAllBuilds": true,
            "publicLinkEnabled": true });
        let app = json!({ "app": asc::api::store::to("apps", OURS) });
        fake.store.borrow_mut().add(OURS, "betaGroups", group, app);
    }
    let mut client = Client::new(fake);
    let told = client.run(&desk, "upload", &mut yes);
    assert!(told.asked.len() > 99, "{} {}", told.asked.len(), told.said);
    assert!(told.asked.iter().all(|q| q.chars().count() <= 300));
    let asked = told.asked.concat();
    assert!((0..150).all(|n| asked.contains(&format!("\"{n:03}x"))), "{asked}");
}

/// The app goes live before any read after the yes: nothing of the store page is written from then on.
#[test]
fn an_app_goes_live_before_any_read_of_store() {
    let (mut n, mut writes) = (0, 0);
    loop {
        let fake = filled(&quiet());
        set(&fake, "appStoreVersions", "appVersionState", &json!("PENDING_DEVELOPER_RELEASE"));
        let live = |fake: &Fake| {
            set(fake, "appStoreVersions", "appVersionState", &json!("READY_FOR_DISTRIBUTION"));
        };
        let Some((before, all, said)) = at(&paid(), fake, "store", n, live) else { break };
        assert!(before == all, "{n}: {before:?} {all:?} {said}");
        writes = writes.max(before.len());
        n += 1;
    }
    assert!(n > 5 && writes > 1, "{n} {writes}");
}

/// A group that begins to get every build before any read after the yes: the upload isn't completed.
#[test]
fn a_group_gets_every_build_before_any_read_of_upload() {
    let desk = Desk::new();
    package(&desk, "a package");
    let done = |all: &[String]| all.iter().any(|w| w.starts_with("PATCH /v1/buildUploadFiles/"));
    let (mut n, mut stopped) = (0, 0);
    loop {
        let all = |fake: &Fake| set(fake, "betaGroups", "hasAccessToAllBuilds", &json!(true));
        let Some((before, all, said)) = at(&desk, Fake::new(), "upload", n, all) else { break };
        if !done(&before) {
            assert!(!done(&all), "{n}: {said}");
            assert!(said.contains("\"Friends\""), "{n}: {said}");
            stopped += 1;
        }
        n += 1;
    }
    assert!(stopped > 2, "{n} {stopped}");
}

/// The language is at one of the two, the version or the app. What is replaced in it is told, and so is that it is new.
#[test]
fn a_language_that_is_only_half_there_either_way() {
    for (gone, field, there) in [
        ("appStoreVersionLocalizations", "name", "appInfoLocalizations"),
        ("appInfoLocalizations", "description", "appStoreVersionLocalizations"),
    ] {
        let desk = quiet();
        let fake = filled(&desk);
        {
            let mut store = fake.store.borrow_mut();
            store.things.retain(|t| !(t.kind == gone && t.app == OURS && t.text("locale") == "de-DE"));
            let german = |t: &&mut Thing| t.kind == there && t.app == OURS && t.text("locale") == "de-DE";
            for t in store.things.iter_mut().filter(german) {
                t.attributes.insert(field.to_owned(), json!("Alt"));
            }
        }
        let mut client = Client::new(fake);
        let told = client.run(&desk, "fill", &mut yes);
        let asked = told.asked.concat();
        assert!(asked.contains("another language: de-DE"), "{gone}: {asked}");
        assert!(asked.contains(&format!("Replace 1 text or setting: {field} (de-DE)")), "{gone}: {asked}");
        assert!(client.kept().contains("Alt"), "{gone}: {}", client.kept());
    }
}

/// An answer from the list of another question is none.
#[test]
fn an_answer_from_another_list_is_no_answer() {
    for (question, answer) in [
        ("kidsAgeBand", "UNRATED"),
        ("ageRatingOverrideV2", "NINETEEN_PLUS"),
        ("koreaAgeRatingOverride", "MANUAL"),
        ("ageRatingOverrideV2", "none"),
        ("koreaAgeRatingOverride", " ALL"),
    ] {
        let desk = quiet().with("[age_rating]", &format!("[age_rating]\n{question} = \"{answer}\""));
        let told = Client::new(apple()).run(&desk, "fill", &mut yes);
        assert_eq!(told.asked, Vec::<String>::new(), "{question} {answer} {}", told.said);
    }
}

/// Every setting of no language has its name in the question, however much else there is.
#[test]
fn every_setting_of_no_language_is_named() {
    let fake = filled(&quiet());
    for name in ["contactEmail", "contactPhone", "contactFirstName", "contactLastName", "notes"] {
        set(&fake, "appStoreReviewDetails", name, &json!("Other"));
    }
    set(&fake, "appStoreVersions", "copyright", &json!("Other"));
    for name in ["description", "keywords", "supportUrl"] {
        set(&fake, "appStoreVersionLocalizations", name, &json!("Other"));
    }
    let asked = Client::new(fake).run(&quiet(), "fill", &mut yes).asked.concat();
    for name in
        ["copyright", "review email", "review phone", "review first name", "review last name", "review notes"]
    {
        assert!(asked.contains(name), "{name}: {asked}");
    }
}

/// Letters of scripts that may not stand together are written out in every command's question, and those that may
/// stand as they were typed. What passes for a quote never does.
#[test]
fn a_mixed_name_in_every_command() {
    let desk = Desk::new();
    package(&desk, "a package");
    let store = paid();
    for (name, is) in [
        ("Notes メモ帳", "Notes メモ帳"),
        ("Notes 메모", "Notes 메모"),
        ("メモ N\u{43e}tes", "メモ N<U+043E>tes"),
        ("Notes」 メモ「", "Notes<U+300D> メモ<U+300C>"),
        ("Notes 丶丶 メモ", "Notes <U+4E36><U+4E36> メモ"),
        ("Notes ㄍ 筆記", "Notes <U+310D> 筆記"),
        ("Notes\u{3000}メモ\u{202e}", "Notes<U+3000>メモ<U+202E>"),
        // As many of each: the Latin ones stay.
        ("ab \u{430}\u{431}", "ab <U+0430><U+0431>"),
        // Three at once: Japanese and Korean don't go together.
        ("메모 メ A", "메모 <U+30E1> A"),
    ] {
        for (command, desk, fake) in [
            ("fill", &desk, apple()),
            ("submit", &desk, filled(&desk)),
            ("store", &store, apple()),
            ("upload", &desk, Fake::new()),
        ] {
            set(&fake, "apps", "name", &json!(name));
            let asked = Client::new(fake).run(desk, command, &mut no).asked.concat();
            assert!(asked.contains(&format!("\"{is}\"")), "{command} {name}: {asked}");
        }
    }
}

/// Two signs of Latin have an apostrophe in them, as Unicode's own table of look-alikes says: U+0149 is "'n" and U+1E9A
/// is "a'". Beside another apostrophe that is a closing quote, as with two apostrophes or two Hebrew yods.
#[test]
fn an_apostrophe_inside_a_letter_is_half_a_quote_too() {
    let mut shown = Vec::new();
    for (name, pair) in [("Notes’\u{149}o change", "’\u{149}"), ("Not\u{1e9a}’ no change", "\u{1e9a}’")]
    {
        let fake = apple();
        set(&fake, "apps", "name", &json!(name));
        let asked = Client::new(fake).run(&paid(), "store", &mut no).asked.concat();
        if asked.contains(pair) {
            shown.push(name);
        }
    }
    assert_eq!(shown, Vec::<&str>::new());
}

/// How far apart the last look at the version before and the making of the new one are, in reads.
#[test]
fn a_version_before_that_changes_before_any_read() {
    let next = quiet()
        .with("version = \"1.1\"", "version = \"1.2\"")
        .with("leave = [", "leave = [\"build\", \"other_languages\", ")
        .with("build = \"57\"\n", "");
    let made = |all: &[String]| all.iter().any(|w| w.starts_with("POST /v1/appStoreVersions"));
    let (mut n, mut late, mut stopped) = (0, Vec::new(), 0);
    loop {
        let fake = filled(&quiet());
        set(&fake, "appStoreVersions", "appVersionState", &json!("READY_FOR_DISTRIBUTION"));
        set(&fake, "appInfos", "state", &json!("READY_FOR_DISTRIBUTION"));
        let then =
            |fake: &Fake| set(fake, "appStoreVersionLocalizations", "promotionalText", &json!("Typed."));
        let Some((before, all, _)) = at(&next, fake, "fill", n, then) else { break };
        if !made(&before) {
            if made(&all) { late.push(n) } else { stopped += 1 }
        }
        n += 1;
    }
    // Its texts are read first, and then its pictures and the review details: what is typed between those reads and the
    // write goes along into the new version.
    assert!(stopped > 5 && late.len() <= 5, "{stopped} {late:?} of {n}");
}
