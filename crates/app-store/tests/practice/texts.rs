//! How the new texts stand on a card: whole, or with both ends, and as many as fit.

use crate::bench::{Desk, PASSWORD, apple};
use crate::client::yes;
use crate::planning::planner;

/// Nobody agrees to words they can't see: a text is there whole, or with both its ends, its length and its file.
#[test]
fn a_text_is_shown_whole_or_with_both_its_ends() {
    let card = |text: &str| {
        let desk = Desk::new().with("Notizen bewahrt, was du schreibst. Schöne Grüße!", text);
        planner(apple()).run(&desk, "fill", &mut yes).ends(0, "").asked.remove(0)
    };
    let whole = card(&format!("One.\\n\\nTwo\\u23CE. {}", "x".repeat(480)));
    assert!(whole.contains("Replace the description, de-DE, with \"One.⏎⏎ Two<U+23CE>. xxx"), "{whole}");
    assert!(whole.matches("xxxxxxxxxx").count() >= 45 && !whole.contains("characters from"), "{whole}");
    let long = card(&format!("{}{}{}", "a".repeat(200), "b".repeat(101), "c".repeat(200)));
    assert!(
        long.contains("the description, de-DE, with 501 characters from \"brief.toml\", which begin \"aaa"),
        "{long}"
    );
    assert!(long.contains("They end \"…ccc") && !long.contains("bbb"), "{long}");
    assert!(long.contains("a…\"") && long.matches("aaaaaaaaaa").count() >= 18, "{long}");
}

/// A text goes on in the next line of the card with a whole word, and a line holds as much as it can.
#[test]
fn a_text_is_read_in_whole_words() {
    let text = |n: usize| (0..n).map(|n| format!("word{n:03}")).collect::<Vec<_>>().join(" ");
    let card = |text: &str| {
        let desk = Desk::new().with("Notizen bewahrt, was du schreibst. Schöne Grüße!", text);
        planner(apple()).run(&desk, "fill", &mut yes).ends(0, "").asked.remove(0)
    };
    let (whole, long) = (card(&text(60)), card(&text(200)));
    let lines: Vec<&str> = whole.lines().filter(|l| l.contains("word0")).collect();
    assert_eq!(lines.len(), 2, "{whole}");
    assert!((0..60).all(|n| whole.contains(&format!("word{n:03}"))), "{whole}");
    assert!(lines[0].ends_with(" …\"") || lines[0].ends_with(" …\"."), "{whole}");
    // Each end of a long one is one piece.
    assert!(
        long.contains("which begin \"word000 word001 ") && long.contains(" word198 word199\"."),
        "{long}"
    );
    assert_eq!(long.lines().filter(|l| l.contains("They end \"…")).count(), 1, "{long}");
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
    // The brief as it was filled in once, and then with new texts of this many characters in each language, and with `more`
    // changes of other kinds.
    let card = |languages: usize, fields: &[&str], more: bool, long: usize| {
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
        let new = format!("{}{}{}", "a".repeat(350), "b".repeat(long - 650), "c".repeat(300));
        let mut brief = all(&new);
        if more {
            brief = brief
                .replace("marketing_url = \"\"", "marketing_url = \"https://example.com/more\"")
                .replace("/help", "/other");
        }
        let desk = desk.with(&all(""), &brief);
        let mut client = planner(fake);
        let card = client.run(&desk, "fill", &mut yes).ends(0, "").asked.remove(0);
        // What each text belongs to, by its line on the card.
        let line =
            |n: &serde_json::Value| card.lines().nth(usize::try_from(n.as_u64().unwrap()).unwrap()).unwrap();
        let sent = client.texts.as_array().into_iter().flatten().map(|one| {
            assert_eq!(one["text"], new);
            line(&one["line"]).to_owned()
        });
        let sent: Vec<String> = sent.collect();
        (card, sent)
    };
    let both = ["whats_new", "description"];
    for (languages, fields, ends, more, long) in [
        (1, &both[..1], 200, false, 700),
        (10, &both[..1], 200, false, 700),
        (20, &both[..1], 60, false, 700),
        (28, &both[..1], 60, false, 700),
        (20, &both, 25, false, 700),
        (28, &both, 0, false, 700),
        // More than a card takes of texts to unfold.
        (28, &both, 0, false, 4_000),
        // More changes than lines, so that several share one.
        (28, &both, 0, true, 700),
    ] {
        let (card, sent) = card(languages, fields, more, long);
        let lines: Vec<&str> = card.lines().skip(1).collect();
        let first = match (languages * fields.len(), ends) {
            (_, 0) if more || long > 700 => {
                "The new texts are too long to show here. Read them in \"brief.toml\".".to_owned()
            }
            (_, 0) => "The new texts are too long to show here. Unfold them, or read them in \"brief.toml\"."
                .to_owned(),
            (1, _) => {
                "1 new text is shortened here to its beginning and its end. Read all of it in \"brief.toml\"."
                    .to_owned()
            }
            (n, _) => format!(
                "{n} new texts are shortened here to their beginning and their end. Read all of them in \"brief.toml\"."
            ),
        };
        assert_eq!(lines[0], first, "{card}");
        // Each is unfolded below the line that names it, also after one of several lines, and none where lines are shared.
        let names = codes[..languages].iter().flat_map(|code| {
            let name = |f: &&str| if *f == "whats_new" { "What's New" } else { "description" };
            fields.iter().map(move |f| format!("the {}, {code}", name(f)))
        });
        let mut names: Vec<String> = names.collect();
        let fit = if more { 0 } else { names.len().min(100_000 / long) };
        assert_eq!(sent.len(), fit, "{card}");
        for line in sent {
            let named =
                |name: &String| [" ", ",", "."].iter().any(|end| line.contains(&format!("{name}{end}")));
            let at = names.iter().position(named).unwrap_or_else(|| panic!("none of its own: {line}"));
            names.remove(at);
        }
        for code in &codes[..languages] {
            assert!(card.contains(&format!("the What's New, {code}")), "no {code} in {card}");
        }
        let texts = languages * fields.len();
        let count = |c: &str| card.matches(c).count();
        assert_eq!(
            count("characters from \"brief.toml\", which begin \""),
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

/// What a line shows only in part can be unfolded below it, as it will be.
#[test]
fn a_shortened_text_can_be_unfolded_below_its_line() {
    let new =
        |folders: usize| format!("Folders.\n{}\nIt opens with (hidden).", "Notes in them. ".repeat(folders));
    let texts = |folders: usize| {
        let written = new(folders).replace('\n', "\\n").replace("(hidden)", PASSWORD);
        let desk = Desk::new().with("Notizen bewahrt, was du schreibst. Schöne Grüße!", &written);
        let mut client = planner(apple());
        let card = client.run(&desk, "fill", &mut yes).ends(0, "").asked.remove(0);
        (card.lines().skip(1).map(str::to_owned).collect::<Vec<_>>(), client.texts)
    };
    let (lines, all) = texts(60);
    let [one] = all.as_array().unwrap().as_slice() else { panic!("{all}") };
    assert_eq!(one["text"], new(60));
    let line = &lines[usize::try_from(one["line"].as_u64().unwrap()).unwrap() - 1];
    assert!(line.contains("which begin \"Folders.⏎"), "{line}");
    // One that is there whole needs none.
    assert!(texts(5).1.is_null());
}
