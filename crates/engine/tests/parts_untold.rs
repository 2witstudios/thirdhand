//! Parts of a page whose website can't be told, and a cursor that can't be seen: neither is taken for the other.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::allows;
use common::parts::*;
use engine::guard::{Question, Said};
use hands::fake::{Does, w};
use hands::{Id, Role};

/// What can't be told is only what is in this page, and never what the cursor is in where that can't be seen.
#[test]
fn a_yes_to_the_parts_that_cant_be_told_is_for_those_of_that_page() {
    let parts = vec![
        text("one of the shop", &["", SHOP]),
        button("Italic", &["about:blank", SHOP]),
        on(w(Role::Page, "Ferries"), &[FERRIES]),
        text("one of the ferries", &["", FERRIES]),
        button("Underline", &["", FERRIES]),
    ];
    let mut desk = shop(parts);
    let _ = look(&desk, Said::Once, None);
    let every = |page| format!("open and use every part of {page} on {UNTOLD}");
    let (shops, ferries) = (every("example.com"), every("ferries.example.net"));
    let seen = look(&desk, Said::Once, Some(UNTOLD));
    assert_eq!(seen.asked(), [OWN, &shops]);
    let text = &seen.out.text;
    assert!(text.contains("one of the shop") && !text.contains("one of the ferries"), "{text}");
    // In the same call the other page's is still shut.
    let steps = act(&desk, Said::Once, &[("click", "Italic", ""), ("click", "Italic", "")]);
    assert_eq!((steps.asked(), desk.record().len()), (vec![OWN, &shops], 2), "{}", steps.out.text);
    desk.caller.kept.push(allows("ferries", None, site(FERRIES)));
    let _ = look(&desk, Said::Once, Some(UNTOLD));
    let steps = act(&desk, Said::Once, &[("click", "Italic", ""), ("click", "Underline", "")]);
    assert_eq!(steps.asked(), [OWN, &shops, &ferries], "{}", steps.out.text);
}

#[test]
fn a_cursor_that_cant_be_seen_is_asked_about_at_each_step() {
    let mut desk = shop(vec![button("Italic", &["", SHOP])]);
    desk.caller.kept.push(allows("shop", None, site(SHOP)));
    let _ = look(&desk, Said::Once, Some(UNTOLD));
    {
        let mut world = desk.fake.world();
        let app = world.apps.remove(0);
        world.apps.push(app.item("Format > Zorp", "cmd+b", vec![Does::Record("Zorp".into())], false));
        world.apps[0].focus = Some(Id(77));
    }
    let part = format!("open and use every part of example.com on {UNTOLD}");
    let somewhere = format!("open and use {UNTOLD}");
    // Whatever was opened before, no key goes there without a question for where that is.
    let click = ("click", "Italic", "");
    for key in ["return", "cmd+b"] {
        let person = |question: &Question| if question.what == part { Said::Once } else { Said::No };
        let heard = act_as(&desk, &person, &[click, ("press", key, "")]);
        assert_eq!(heard.asked(), [&part, &somewhere], "{key}: {}", heard.out.text);
    }
    assert_eq!(desk.record(), ["Italic", "Italic"]);
    // And one yes is for one key.
    let heard = act(&desk, Said::Once, &[click, ("press", "cmd+b", ""), ("press", "cmd+b", "")]);
    let asked = heard.asked();
    assert_eq!(asked.iter().filter(|q| **q == somewhere).count(), 2, "{asked:?}\n{}", heard.out.text);
    assert!(!asked.iter().any(|q| q.starts_with(common::ONCE_MORE)), "{asked:?}");
    assert_eq!(desk.record()[2..], ["Italic", "Zorp", "Zorp"], "{}", heard.out.text);
}

#[test]
fn a_part_that_cant_be_told_in_another_is_one_with_that_and_a_known_one_isnt() {
    let desk = browser(vec![
        w(Role::Window, "Paper"),
        text("the page", &["data:,"]),
        text("a part in it", &["", "data:,"]),
        text("a known one", &[PAY, "data:,"]),
        text("one in that", &["", PAY, "data:,"]),
    ]);
    let own = format!("open and use {UNTOLD}{PARTS}");
    let seen = look(&desk, Said::Once, None);
    assert_eq!(seen.asked(), [own.as_str()]);
    let text = &seen.out.text;
    assert!(text.contains("the page") && text.contains("a part in it"), "{text}");
    assert!(!text.contains("a known one") && !text.contains("one in that"), "{text}");
    let seen = look(&desk, Said::Once, Some("pay.example.net"));
    assert_eq!(seen.asked(), [own, asks("pay.example.net", UNTOLD)]);
    assert!(seen.out.text.contains("a known one") && !seen.out.text.contains("one in that"));
}

/// Two files have the same name for a person, and one that shows another isn't that one.
#[test]
fn a_file_in_a_file_is_asked_about_by_itself() {
    let mut desk = browser(vec![
        w(Role::Window, "Paper"),
        text("the page", &["file:///one.html"]),
        text("another in it", &["file:///two.html", "file:///one.html"]),
    ]);
    let file = "a page that is no website's";
    let own = format!("open and use {file}");
    assert_eq!(look(&desk, Said::Once, None).asked(), [own.as_str()]);
    // The yes for a job is a rule, and none can say which file.
    desk.caller.job = Some("a".into());
    let seen = look(&desk, Said::Once, None);
    assert_eq!(seen.asked(), [format!("{own}. Any longer yes is for {file} anywhere, and not only there")]);
    let text = &seen.out.text;
    assert!(text.contains("the page") && !text.contains("another in it"), "{text}");
}
