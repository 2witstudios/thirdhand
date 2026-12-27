//! A client that shows a whole plan on one card: a line for each change, and one yes for all of them.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::fs;

use app_store::check::AGE;
use asc::api::Fake;
use asc::api::store::OURS;
use serde_json::{Value, json};

use crate::asking::all;
use crate::bench::{Desk, apple};
use crate::client::{Client, answer, nobody, yes};
use crate::uploading::built;

fn planner(fake: Fake) -> Client {
    Client { plans: true, ..Client::new(fake) }
}

fn unanswered(why: &str) -> Value {
    answer("cancel", &Value::Null, &json!({"dev.purepoint/unanswered": why}))
}

#[test]
fn a_whole_brief_is_one_card_with_a_line_for_each_change() {
    let told = planner(apple()).run(&Desk::new(), "fill", &mut yes).ends(0, "");
    let [card] = &told.asked[..] else { panic!("{:?}", told.asked) };
    let lines: Vec<&str> = card.lines().collect();
    assert_eq!(lines[0], "Fill in \"Notes\" (com.example.notes) 1.1 for iOS?");
    assert_eq!(lines.len(), 58, "{card}");
    let ages = lines.iter().filter(|l| l.starts_with("Age rating: ")).count();
    // Apple has the one about gambling already.
    assert_eq!(ages, AGE.len() - 1, "{card}");
    assert_eq!(lines.iter().collect::<BTreeSet<_>>().len(), lines.len(), "one stands there twice: {card}");
    // What reaches people comes first, then what the person states, then what is replaced, then what fills a gap.
    let order = [
        "Release it by itself on 10 January 2027, 09:00 UTC, or once Apple approves it if that is later.",
        "Give build 57 to TestFlight group \"Friends\": its testers get it at once.",
        "Tell Apple that build 57 uses no encryption that needs export papers: a legal statement, for good, and the \
         first about this build.",
        "Give App Review the demo account.",
        "Age rating: infrequent mature or suggestive themes.",
        "Age rating: no user-generated content.",
        "Replace the keywords, en-US, with \"notes,write,paper\".",
        "Replace the primary category with \"PRODUCTIVITY\".",
        "A copy of what is replaced is saved on this computer first.",
        "Fill the empty subtitle, en-US, with \"Write it down\".",
        "Add 2 screenshots for iPhone dynamic island large, en-US.",
        "Add 1 video for iPhone dynamic island large, en-US.",
    ];
    let at = order.map(|o| lines.iter().position(|l| *l == o).unwrap_or_else(|| panic!("no {o} in {card}")));
    assert!(at.is_sorted(), "{at:?} {card}");
}

/// In parts a new language is one word for all its texts, and orders are counted. A card has room for each.
#[test]
fn a_new_language_and_an_order_are_told_one_by_one() {
    let fake = apple();
    fake.store.borrow_mut().things.retain(|t| t.text("locale") != "de-DE");
    let told = planner(fake).run(&Desk::new(), "fill", &mut yes);
    for line in [
        "The store page gets another language: de-DE.",
        "Fill the empty description, de-DE, with \"Notizen bewahrt, was du schreibst. Schöne Grüße!\".",
        "Fill the empty name, de-DE, with \"Notizen\".",
    ] {
        assert!(told.asked[0].lines().any(|l| l == line), "no {line} in {}", told.asked[0]);
    }

    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    fake.store.borrow_mut().things.reverse();
    let told = planner(fake).run(&desk, "fill", &mut yes).ends(0, "");
    let orders: Vec<&str> = told.asked[0].lines().filter(|l| l.contains("order of")).collect();
    assert_eq!(
        orders,
        ["de-DE", "en-US"]
            .map(|l| format!("Change the order of the screenshots for iPhone dynamic island large, {l}."))
    );
}

/// What was there before stands beside what comes, and an answer about age that changes comes before the others.
#[test]
fn a_change_says_what_was_there() {
    let (desk, fake) = (Desk::new(), apple());
    desk.run("fill", &fake).ends(0, "");
    for t in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "ageRatingDeclarations") {
        t.attributes.insert("contests".to_owned(), json!("FREQUENT"));
        t.attributes.insert("advertising".to_owned(), Value::Null);
    }
    for t in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "appStoreVersions") {
        t.attributes.insert("releaseType".to_owned(), json!("MANUAL"));
    }
    let told = planner(fake).run(&desk, "fill", &mut yes);
    let lines: Vec<&str> = told.asked[0].lines().collect();
    assert_eq!(
        lines[1..4],
        [
            "Release it by itself on its date, or once Apple approves it if that is later. Until now: released by hand.",
            "Age rating: no contests, until now frequent.",
            "Age rating: no advertising.",
        ]
    );
}

/// Nobody agrees to words they can't see: a text is there whole, or with both its ends, its length and its file.
#[test]
fn a_text_is_shown_whole_or_with_both_its_ends() {
    let card = |text: &str| {
        let desk = Desk::new().with("Notizen bewahrt, was du schreibst. Schöne Grüße!", text);
        planner(apple()).run(&desk, "fill", &mut yes).ends(0, "").asked.remove(0)
    };
    let whole = card(&format!("One.\\n\\nTwo\\u23CE. {}", "x".repeat(480)));
    assert!(whole.contains("Replace the description, de-DE, with \"One.⏎⏎Two<U+23CE>. xxx"), "{whole}");
    assert!(whole.matches("xxxxxxxxxx").count() >= 45 && !whole.contains("characters from"), "{whole}");
    let long = card(&format!("{}{}{}", "a".repeat(200), "b".repeat(101), "c".repeat(200)));
    assert!(
        long.contains("the description, de-DE, with 501 characters from \"brief.toml\", which begin \"aaa"),
        "{long}"
    );
    assert!(long.contains("They end \"…ccc") && !long.contains("bbb"), "{long}");
    assert!(long.contains("a…\"") && long.matches("aaaaaaaaaa").count() >= 18, "{long}");
}

/// A release in many languages is ordinary. All its long texts are shortened alike, as little as the card allows, and
/// the card says so first. Only when their ends don't fit either are the texts left out, and never a change.
#[test]
fn many_texts_are_shortened_alike_before_they_are_left_out() {
    let codes = [
        "ar-SA", "ca", "cs", "da", "el", "en-AU", "en-CA", "en-GB", "es-ES", "es-MX", "fi", "fr-CA", "fr-FR",
        "he", "hi", "hr", "hu", "id", "it", "ja", "ko", "ms", "nl-NL", "no", "pl", "pt-BR", "pt-PT", "ro",
    ];
    const REST: &str = r#"subtitle = ""
privacy_policy_url = "https://example.com/privacy"
keywords = "notes"
support_url = "https://example.com/help"
marketing_url = ""
screenshots = {}
previews = {}
"#;
    // The brief as it was filled in once, and then with new texts of 700 characters in each language.
    let card = |languages: usize, fields: &[&str]| {
        let (desk, fake, path) = (Desk::new(), apple(), "[categories]");
        let part = |code: &str, text: &str| {
            let texts = ["whats_new", "description", "promotional_text"].map(|f| {
                let long = fields.contains(&f) && !text.is_empty();
                format!("{f} = \"{}\"\n", if long { text } else { "Old." })
            });
            format!("[language.{code}]\nname = \"Notes {code}\"\n{}{REST}", texts.concat())
        };
        let all = |text: &str| codes[..languages].iter().map(|c| part(c, text)).collect::<String>();
        let desk = desk.with(path, &format!("{}{path}", all("")));
        desk.run("fill", &fake).ends(0, "");
        let new = format!("{}{}{}", "a".repeat(350), "b".repeat(50), "c".repeat(300));
        let desk = desk.with(&all(""), &all(&new));
        planner(fake).run(&desk, "fill", &mut yes).ends(0, "").asked.remove(0)
    };
    let both = ["whats_new", "description"];
    for (languages, fields, ends) in [
        (1, &both[..1], 200),
        (10, &both[..1], 200),
        (20, &both[..1], 60),
        (28, &both[..1], 60),
        (20, &both, 25),
        (28, &both, 0),
    ] {
        let card = card(languages, fields);
        let lines: Vec<&str> = card.lines().skip(1).collect();
        let first = match (languages * fields.len(), ends) {
            (_, 0) => "The new texts are too long to show here. Read them in \"brief.toml\".".to_owned(),
            (1, _) => {
                "1 new text is shortened here to its beginning and its end. Read all of it in \"brief.toml\"."
                    .to_owned()
            }
            (n, _) => format!(
                "{n} new texts are shortened here to their beginning and their end. Read all of them in \"brief.toml\"."
            ),
        };
        assert_eq!(lines[0], first, "{card}");
        for code in &codes[..languages] {
            assert!(card.contains(&format!("the What's New, {code}")), "no {code} in {card}");
        }
        let texts = languages * fields.len();
        let count = |c: &str| card.matches(c).count();
        assert_eq!(
            count("with 700 characters from \"brief.toml\", which begin \""),
            if ends == 0 { 0 } else { texts }
        );
        // Both ends of each are as long as they can be, and as long as all the others.
        for end in ["a", "c"] {
            let run = end.repeat(10);
            let has: usize = lines.iter().map(|l| l.matches(&run).count()).sum();
            assert!(
                has <= texts * ends / 10 && (ends == 0 || has >= texts * (ends / 10 - 2)),
                "{has} {card}"
            );
        }
        assert!(!card.contains("bbb"), "{card}");
    }
}

/// What the person thought about for ten minutes, the plan has to rest on still. If not, none of it is done, and the
/// new plan is asked about.
#[test]
fn nothing_is_begun_when_something_changed_before_the_yes() {
    // In what can only be written late: after the version, the build and the pictures.
    for (kind, name) in [("appInfoLocalizations", "subtitle"), ("ageRatingDeclarations", "contests")] {
        let mut client = planner(apple());
        let site = client.apple.clone();
        let mut writes = Vec::new();
        let mut person = |q: &str| {
            writes.push(site.fake().writes().len());
            if writes.len() == 1 {
                for t in site.fake().store.borrow_mut().things.iter_mut().filter(|t| t.kind == kind) {
                    t.attributes.insert(name.to_owned(), json!("FREQUENT"));
                }
            }
            yes(q)
        };
        let told = client.run(&Desk::new(), "fill", &mut person).ends(0, "They are asked again");
        assert!(told.said.contains("changed ") && told.said.contains("FREQUENT"), "{}", told.said);
        assert_eq!((writes, told.asked.len()), (vec![0, 0], 2), "{name}");
        let says = if name == "contests" {
            "no contests, until now frequent"
        } else {
            "Replace the subtitle, de-DE"
        };
        assert!(!told.asked[0].contains(says) && told.asked[1].contains(says), "{}", told.asked[1]);
    }
}

/// A change that comes while it writes can only stop it in the middle. Then it says what is done and what isn't, and a
/// file that changed after the yes changes nothing.
#[test]
fn a_change_while_it_writes_ends_with_what_is_done_and_what_is_left() {
    let (desk, fake) = (Desk::new(), apple());
    let file = desk.dir.join("brief.toml");
    let begun = Cell::new(false);
    let then = |fake: &Fake| {
        if fake.writes().is_empty() || begun.replace(true) {
            return;
        }
        fs::write(&file, "nothing of it is left").unwrap();
        for t in fake.store.borrow_mut().things.iter_mut().filter(|t| t.kind == "appInfoLocalizations") {
            t.attributes.insert("subtitle".to_owned(), json!("Theirs"));
        }
    };
    let said = crate::meanwhile::each(&desk, &fake, &then);
    assert!(begun.get() && said.contains("wrote   version") && said.contains("Stopped there"), "{said}");
    assert!(said.contains("left    de-DE subtitle") && !said.contains("left    version"), "{said}");
    let store = fake.store.borrow();
    assert!(store.all("appStoreVersions").any(|v| v.text("copyright") == "2026 Example Ltd"), "{said}");
}

#[test]
fn what_changes_at_every_yes_is_given_up() {
    let mut client = planner(apple());
    let site = client.apple.clone();
    let mut n = 0;
    let mut person = |q: &str| {
        n += 1;
        for t in site.fake().store.borrow_mut().things.iter_mut().filter(|t| t.kind == "appInfoLocalizations")
        {
            t.attributes.insert("subtitle".to_owned(), json!(format!("Theirs {n}")));
        }
        yes(q)
    };
    let told = client.run(&Desk::new(), "fill", &mut person).ends(1, "Nothing was done");
    assert_eq!((told.asked.len(), client.apple.fake().writes().len()), (3, 0));
}

/// A card can send the person to the brief. If that isn't what it was, they may have read something else.
#[test]
fn a_brief_that_changed_before_the_yes_is_not_carried_out() {
    let (desk, mut client) = (Desk::new(), planner(apple()));
    let file = desk.dir.join("brief.toml");
    let other = fs::read_to_string(&file).unwrap().replace("2026 Example Ltd", "2026 Somebody Else");
    let mut person = |q: &str| {
        fs::write(&file, &other).unwrap();
        yes(q)
    };
    let told = client.run(&desk, "fill", &mut person).ends(1, "Nothing was done");
    assert_eq!((told.asked.len(), client.apple.fake().writes().len()), (1, 0));
}

#[test]
fn one_yes_is_for_all_of_it_and_then_nothing_is_left_to_ask() {
    for (command, desk, fake) in all() {
        let mut client = planner(fake);
        let told = client.run(&desk, command, &mut yes).ends(0, "");
        assert_eq!(told.asked.len(), 1, "{command}: {:?}", told.asked);
        assert!(told.asked[0].lines().count() > 1, "{command}");
        let writes = client.apple.fake().writes().len();
        client.run(&desk, command, &mut nobody).ends(0, "");
        assert_eq!(client.apple.fake().writes().len(), writes);
    }
}

/// Nobody was asked, so they are asked in parts. Those say the same as if there had been no card.
#[test]
fn a_card_that_cant_be_shown_is_asked_in_parts() {
    let plain = Client::new(apple()).run(&Desk::new(), "fill", &mut yes).asked;
    for why in ["plan", "invalid"] {
        let mut first = true;
        let mut person = |text: &str| if std::mem::take(&mut first) { unanswered(why) } else { yes(text) };
        let told = planner(apple()).run(&Desk::new(), "fill", &mut person).ends(0, "");
        assert_eq!(told.asked[1..], plain[..], "{why}");
        // Their no to a part is one to all of it.
        let mut first = true;
        let no = answer("decline", &Value::Null, &json!({"dev.purepoint/answered-by": "person"}));
        let mut person = |_: &str| if std::mem::take(&mut first) { unanswered(why) } else { no.clone() };
        let mut client = planner(apple());
        let told = client.run(&Desk::new(), "fill", &mut person).ends(4, "didn't allow it");
        assert_eq!((told.asked.len(), client.apple.fake().writes().len()), (2, 0));
    }
}

/// Anything else than their yes is a no, and isn't asked again in another way.
#[test]
fn a_card_without_their_yes_is_the_end_of_it() {
    let person = json!({"dev.purepoint/answered-by": "person"});
    for (said, why) in [
        (answer("decline", &Value::Null, &person), "didn't allow it"),
        (unanswered("timeout"), "didn't answer in time"),
        (unanswered("withdrawn"), "was withdrawn before"),
        (unanswered("nobody"), "couldn't be asked"),
        // The call has asked as often as it can. Asked once more, PurePoint would end it.
        (unanswered("limit"), "asked too many questions already"),
        (answer("accept", &json!({"allow": "once"}), &Value::Null), "couldn't be asked"),
        (answer("accept", &json!({"allow": "always"}), &person), "couldn't be asked"),
        (
            answer("accept", &json!({"allow": "once"}), &json!({"dev.purepoint/unanswered": "plan"})),
            "couldn't be asked",
        ),
    ] {
        for (command, desk, fake) in all() {
            let before = fake.writes().len();
            let mut client = planner(fake);
            let told = client.run(&desk, command, &mut |_| said.clone()).ends(4, why);
            assert_eq!(told.asked.len(), 1, "{command}: {said}");
            assert_eq!(client.apple.fake().writes().len(), before, "{command}: {said}");
        }
    }
}

/// Whoever can show a plan and can't keep it from its agents asks nobody.
#[test]
fn a_plan_alone_is_no_way_to_the_person() {
    let mut client = Client { asks: false, ..planner(apple()) };
    client.run(&Desk::new(), "fill", &mut nobody).ends(4, "can't be asked from here");
}

/// One call can ask sixteen times, and a card that couldn't be shown was one of them.
#[test]
fn sixteen_parts_are_asked_and_after_a_card_only_fifteen() {
    let mut seen = Vec::new();
    for n in 1..60 {
        let fake = || {
            let fake = Fake::new();
            for n in 0..n {
                let about = json!({ "name": format!("{n:02}{}", "x".repeat(80)), "isInternalGroup": false,
                    "hasAccessToAllBuilds": true });
                let app = json!({ "app": asc::api::store::to("apps", OURS) });
                fake.store.borrow_mut().add(OURS, "betaGroups", about, app);
            }
            fake
        };
        let desk = built();
        let parts = Client::new(fake()).run(&desk, "upload", &mut yes).asked.len();
        let mut first = true;
        let mut person = |q: &str| if std::mem::take(&mut first) { unanswered("plan") } else { yes(q) };
        let after = planner(fake()).run(&desk, "upload", &mut person).asked.len() - 1;
        if parts == 0 {
            break;
        }
        assert_eq!(after, if parts > 15 { 0 } else { parts }, "{n} groups");
        seen.push(parts);
    }
    assert_eq!(seen.last(), Some(&16), "{seen:?}");
}
