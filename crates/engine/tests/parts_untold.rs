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
    let every = |page| format!("open and use every part of {page} whose website can't be told");
    let (shops, ferries) = (every("example.com"), every("ferries.example.net"));
    let seen = look(&desk, Said::Once, Some(UNTOLD));
    assert_eq!(seen.asked(), [OWN, &shops]);
    let text = &seen.out.text;
    assert!(text.contains("one of the shop") && !text.contains("one of the ferries"), "{text}");
    // What is in a page that can't be told may act on any page of its window. In the other's own such parts nobody is let.
    let steps = act(&desk, Said::Once, &[("click", "Italic", ""), ("click", "Italic", "")]);
    assert_eq!(
        (steps.asked(), desk.record().len()),
        (vec![OWN, &shops, "open and use ferries.example.net"], 2),
        "{}",
        steps.out.text
    );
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
    let part = "open and use every part of example.com whose website can't be told".to_owned();
    let somewhere = format!("open and use {UNTOLD}");
    // Whatever was opened before, no key goes there without a question for where that is.
    let click = ("click", "Italic", "");
    for key in ["return", "cmd+b"] {
        let person = |question: &Question| if question.what == part { Said::Once } else { Said::No };
        let heard = act_as(&desk, &person, &[click, ("press", key, "")]);
        assert_eq!(heard.asked(), [&part, &somewhere], "{key}: {}", heard.out.text);
    }
    assert_eq!(desk.record(), ["Italic", "Italic"]);
    // And one yes is for one key, so none that lasts is spoken of.
    desk.caller.job = Some("a".into());
    let heard = act(&desk, Said::Once, &[click, ("press", "cmd+b", ""), ("press", "cmd+b", "")]);
    let blind = |q: &&Question| q.what == somewhere;
    assert!(heard.asked.iter().filter(blind).all(|q| q.told(true, true) == somewhere), "{:?}", heard.asked);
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
    let seen = look(&desk, Said::Once, None);
    assert_eq!(seen.asked(), [WHOLE]);
    let text = &seen.out.text;
    assert!(text.contains("the page") && text.contains("a part in it"), "{text}");
    assert!(!text.contains("a known one") && !text.contains("one in that"), "{text}");
    let seen = look(&desk, Said::Once, Some("pay.example.net"));
    assert_eq!(seen.asked(), [WHOLE, &asks("pay.example.net", UNTOLD)]);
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
    let own = "open and use any page that is no website's";
    let first = look(&desk, Said::Once, None);
    assert_eq!((first.asked(), first.asked[0].told(true, true).as_str()), (vec![own], own));
    // The yes for a job is a rule, and none can say which file.
    desk.caller.job = Some("a".into());
    let seen = look(&desk, Said::Once, None);
    let more = "A yes for once is for no more than that. A longer yes is for every page that is no website's";
    assert_eq!(seen.asked[0].told(true, false), format!("{own}. {more}"));
    assert_eq!((seen.asked(), seen.asked[0].told(false, false).as_str()), (vec![own], own));
    let told = &seen.out.text;
    assert!(told.contains("the page") && !told.contains("another in it"), "{told}");
    // A part goes by the page around it.
    let mut desk = shop(vec![text("a file in the shop", &["file:///two.html", SHOP])]);
    desk.caller.job = Some("a".into());
    let _ = look(&desk, Said::Once, None);
    let part = look(&desk, Said::Once, Some("a page that is no website's"));
    let every = "open and use every part of example.com that is no website's";
    assert_eq!(part.asked(), [OWN, every]);
    assert_eq!(part.asked[1].told(true, false), format!("{every}. {more}"));
    assert!(part.out.text.contains("a file in the shop"), "{}", part.out.text);
}

/// As long as the call lasts a yes is for every page that its question names, and not for the one that was there alone.
#[test]
fn a_yes_for_once_goes_along_to_the_next_page_of_the_same_kind() {
    let link = |at: &[&str]| on(w(Role::Button, "Next page"), at).on(0).does(vec![Does::Page(1)]);
    let desk = browser(vec![
        w(Role::Window, "Shop"),
        link(&[SHOP]),
        button("Bold", &[PAY, SHOP]).on(0),
        text("another page", &["https://example.com/other"]).on(1),
        button("Italic", &[PAY, "https://example.com/other"]).on(1),
    ]);
    told(&desk, "pay.example.net");
    let steps = [("click", "Bold", ""), ("click", "Next page", ""), ("click", "Italic", "")];
    let heard = act(&desk, Said::Once, &steps);
    assert_eq!(heard.asked(), [OWN, PART], "{}", heard.out.text);
    assert_eq!(desk.record(), ["Bold", "Italic"], "{}", heard.out.text);

    let desk = browser(vec![
        w(Role::Window, "Paper"),
        link(&["file:///one.html"]),
        button("Italic", &["file:///two.html"]).on(1),
    ]);
    let heard = act(&desk, Said::Once, &steps[1..]);
    assert_eq!(heard.asked(), ["open and use any page that is no website's"], "{}", heard.out.text);
    assert_eq!(desk.record(), ["Italic"], "{}", heard.out.text);
}

/// A key without a control, while the cursor is in a part that nobody was asked about.
#[test]
fn a_key_in_a_closed_part_goes_nowhere_unasked() {
    let somewhere = format!("open and use {UNTOLD}");
    for seen in [true, false] {
        for key in ["cmd+b", "x"] {
            let desk = shop(vec![on(w(Role::Field, "Name"), &[PAY, SHOP])]);
            {
                let mut world = desk.fake.world();
                let app = world.apps.remove(0);
                world.apps.push(app.item("Format > Zorp", "cmd+b", vec![Does::Record("Zorp".into())], false));
                let name = world.apps[0].controls().iter().find(|c| c.label == "Name").unwrap().id;
                world.apps[0].focus = Some(if seen { name } else { Id(77) });
            }
            let no = act(&desk, Said::No, &[("press", key, "")]);
            assert!(no.out.failed && no.asked.len() == 1 && desk.record().is_empty(), "{}", no.out.text);
            // Nor after a yes to the page around alone.
            let page = |question: &Question| if question.what == OWN { Said::Once } else { Said::No };
            let no = act_as(&desk, &page, &[("press", key, "")]);
            assert!(no.out.failed && no.asked.len() <= 2 && desk.record().is_empty(), "{}", no.out.text);
            let yes = act(&desk, Said::Once, &[("press", key, "")]);
            // Being there comes first. What the key does is asked about after that, as anywhere.
            let asked: Vec<_> = yes.asked().into_iter().filter(|q| q.starts_with("open and use")).collect();
            assert!(asked.contains(&OWN) && asked.len() == 2, "{seen} {key} {asked:?}\n{}", yes.out.text);
            assert_eq!(asked.contains(&PART), seen, "{key} {asked:?}\n{}", yes.out.text);
            assert_eq!(asked.contains(&somewhere.as_str()), !seen, "{key} {asked:?}\n{}", yes.out.text);
            // What writes needs to know where.
            let refused = yes.out.text.contains("It can't be told what the cursor is in");
            assert_eq!(refused, !seen && key == "x", "{seen} {key}\n{}", yes.out.text);
            assert_eq!(yes.out.failed, refused, "{seen} {key}\n{}", yes.out.text);
            assert_eq!(desk.record().len(), usize::from(key == "cmd+b"), "{seen} {key}\n{}", yes.out.text);
        }
    }
}

/// Which file it is no question says, and so the yes is for those in the app's other windows as well.
#[test]
fn a_yes_for_once_to_a_file_is_for_the_one_in_the_other_window() {
    let mut desk = browser(vec![
        w(Role::Window, "One"),
        button("Bold", &["file:///one.html"]),
        w(Role::Window, "Two"),
        button("Italic", &["file:///two.html"]),
    ]);
    let file = "open and use any page that is no website's";
    let heard = act(&desk, Said::Once, &[("click", "Bold", ""), ("click", "Italic", "")]);
    assert_eq!((heard.asked(), desk.record()), (vec![file], vec!["Bold".into(), "Italic".into()]));

    // A cursor that can't be seen is asked about at each key, and the file beside it isn't.
    let app = desk.fake.world().apps.remove(0);
    let mut app = app.item("Format > Zorp", "cmd+b", vec![Does::Record("Zorp".into())], false);
    app.focus = Some(Id(77));
    desk = common::Desk::new(vec![app]);
    desk.caller = common::here();
    let heard = act(&desk, Said::Once, &[("press", "cmd+b", ""), ("press", "cmd+b", "")]);
    let count = |what: &str| heard.asked().iter().filter(|q| **q == what).count();
    let somewhere = format!("open and use {UNTOLD}");
    assert_eq!((count(file), count(&somewhere)), (1, 2), "{:?}\n{}", heard.asked(), heard.out.text);
}

/// What an agent was told of on the page before is no other control by that name on this one, be it in a part or not.
#[test]
fn a_name_from_the_page_before_doesnt_keep_a_part_from_being_asked_for() {
    let first = [
        w(Role::Window, "Shop"),
        on(w(Role::Button, "Next page"), &[SHOP]).on(0).does(vec![Does::Page(1)]),
        button("Italic", &[SHOP]).on(0),
        button("Bold", &[PAY, SHOP]).on(0),
    ];
    for part in ["", PAY, FERRIES] {
        let next = [
            text("another page", &[SHOP]).on(1),
            button("Bold", &[part, SHOP]).on(1),
            button("Italic", &[part, SHOP]).on(1),
        ];
        let desk = browser(first.iter().cloned().chain(next).collect());
        told(&desk, "pay.example.net");
        assert!(!act(&desk, Said::Once, &[("click", "Next page", "")]).out.failed);
        let name = place(&[part]).sites()[0].to_string();
        told(&desk, &name);
        let asks = if part.is_empty() {
            "open and use every part of example.com whose website can't be told".to_owned()
        } else {
            asks(&name, "example.com")
        };
        for target in ["Bold", "Italic"] {
            let heard = act(&desk, Said::Once, &[("click", target, "")]);
            assert_eq!(heard.asked(), [OWN, &asks], "{target}: {}", heard.out.text);
        }
        assert_eq!(desk.record(), ["Bold", "Italic"]);
    }
}
