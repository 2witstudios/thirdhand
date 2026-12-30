//! Parts of a page from another website, where every website is asked about first: a look by name and a step ask for them,
//! and a yes is for that website in pages of the one around it alone.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;

use common::allows;
use common::parts::*;
use engine::guard::{Guard, Question, Said, Verdict};
use engine::receipt::Receipt;
use engine::rules::{Answer, Rule, Whose};
use engine::table::Table;
use hands::fake::{FakeApp, w};
use hands::{Action, Id, Role, View};

#[test]
fn a_look_by_its_name_asks_for_the_page_around_and_then_for_the_part() {
    let desk = shop(Vec::new());
    let first = look(&desk, Said::Once, None);
    assert_eq!(first.asked(), [OWN]);
    // Once is for one call, so it is asked again in the next.
    for _ in 0..2 {
        let part = look(&desk, Said::Once, Some("pay.example.net"));
        assert_eq!(part.asked(), [OWN, PART]);
        assert!(
            part.out.text.contains("\"Bold\"") && !part.out.text.contains("Next page"),
            "{}",
            part.out.text
        );
        // Each is about one place, so it can be answered for good.
        assert!(part.asked.iter().all(|one| one.always.is_some() && one.never.is_some()), "{:?}", part.asked);
        // For more than what it names, which it says where such a yes can be given.
        let more = "A yes for once is for no more than that. A longer yes is for pay.example.net everywhere";
        assert_eq!(part.asked[0].told(true, true), OWN);
        assert_eq!(part.asked[1].told(false, false), PART);
        assert_eq!(part.asked[1].told(true, false), PART, "there is no job");
        assert_eq!(part.asked[1].told(false, true), format!("{PART}. {more}"));
    }
}

#[test]
fn a_step_asks_for_the_part_that_its_control_was_told_in() {
    let desk = shop(Vec::new());
    told(&desk, "pay.example.net");
    let number = look(&desk, Said::Once, Some("pay.example.net")).out.text;
    let number = number.lines().find(|l| l.contains("\"Bold\"")).unwrap();
    let number = number.trim().trim_start_matches('[').split(']').next().unwrap().to_owned();
    for target in ["Bold", &number] {
        let before = desk.record().len();
        let done = act(
            &desk,
            Said::Once,
            &[("click", target, ""), ("click", target, ""), ("click", "Next page", "")],
        );
        assert_eq!(done.asked(), [OWN, PART], "{}", done.out.text);
        assert_eq!(desk.record()[before..], ["Bold", "Bold", "Next page"], "{}", done.out.text);
    }
}

#[test]
fn with_the_page_around_allowed_only_the_part_is_asked_for_and_can_be_for_good() {
    let mut desk = shop(Vec::new());
    desk.caller.kept.push(allows("shop", None, site(SHOP)));
    let part = look(&desk, Said::Once, Some("pay.example.net"));
    assert_eq!(part.asked(), [PART]);
    for heard in [part, act(&desk, Said::Once, &[("click", "Bold", "")])] {
        assert_eq!(heard.asked(), [PART], "{}", heard.out.text);
        let one = &heard.asked[0];
        assert_eq!(one.always.as_ref().unwrap().place, Some(site(PAY)));
        assert!(one.never.is_some() && one.each_time.is_none(), "{one:?}");
    }
    assert_eq!(desk.record(), ["Bold"]);
    // Said for good it isn't asked again.
    let always = look(&desk, Said::Always, Some("pay.example.net"));
    desk.caller.kept.push(always.asked[0].always.clone().unwrap());
    let done = act(&desk, Said::No, &[("click", "Bold", "")]);
    assert!(done.asked.is_empty() && !done.out.failed, "{}", done.out.text);
}

#[test]
fn after_a_no_the_agent_hears_of_the_page_around_alone() {
    for said in [Said::No, Said::Nothing, Said::Nobody] {
        let desk = shop(Vec::new());
        told(&desk, "pay.example.net");
        for heard in [look(&desk, said, Some("pay.example.net")), act(&desk, said, &[("click", "Bold", "")])]
        {
            assert_eq!(heard.asked.len(), 1);
            assert!(heard.out.failed && !heard.out.text.contains("pay.example.net"), "{}", heard.out.text);
            assert!(!heard.out.text.contains("inner") && desk.record().is_empty(), "{}", heard.out.text);
        }
    }
}

/// Whoever isn't told a name can't find out by guessing it what is in a page.
#[test]
fn a_guessed_name_says_nothing_of_a_closed_page() {
    for said in [Said::No, Said::Nothing] {
        for never in [false, true] {
            let hears = |guess: &str| {
                let mut desk = shop(Vec::new());
                if never {
                    let rule = Rule { answer: Answer::Never, ..allows("no", None, site(PAY)) };
                    desk.caller.layers[0].rules.push(rule);
                }
                let looks = look(&desk, said, Some(guess));
                let acts = act(&desk, said, &[("click", "Bold", "")]);
                assert_eq!(looks.asked(), ["open and use example.com"]);
                assert_eq!(acts.asked(), ["open and use example.com"]);
                (looks.out.text.replace(guess, "it"), acts.out.text)
            };
            assert_eq!(hears("pay.example.net"), hears("ferries.example.net"));
        }
    }
    // Nor by a name that only another agent was told.
    let mut desk = shop(Vec::new());
    desk.caller.agent = Some(Whose::Connection(1));
    told(&desk, "pay.example.net");
    desk.caller.agent = Some(Whose::Connection(2));
    let guess = look(&desk, Said::No, Some("pay.example.net"));
    assert_eq!(guess.asked(), ["open and use example.com"]);
    let guess = act(&desk, Said::No, &[("click", "Bold", "")]);
    assert_eq!(guess.asked(), ["open and use example.com"]);
}

/// A page can have so many parts that an answer names only the first of them.
#[test]
fn a_name_that_wasnt_told_is_as_good_as_a_guessed_one() {
    let at = |n: usize| format!("https://part-{n:02}.with.a.long.name.example.org/");
    let desk = shop((0..40).map(|n| text("inner", &[&at(n), SHOP])).collect());
    let first = look(&desk, Said::Once, None).out.text;
    // The line of a page has its name as well, and is no answer to what can be asked for.
    let (_, notice) = first.split_once("Not shown").unwrap();
    let named = |n: usize| notice.contains(&format!("part-{n:02}."));
    assert!(named(0) && !named(39), "{first}");
    for (n, there) in [(0, true), (39, false)] {
        let name = format!("part-{n:02}.with.a.long.name.example.org");
        let asked = look(&desk, Said::Once, Some(&name));
        let part = there.then(|| asks(&name, "example.com"));
        let all: Vec<String> = std::iter::once(OWN.to_owned()).chain(part).collect();
        assert_eq!(asked.asked(), all);
    }
}

#[test]
fn a_never_for_either_is_refused_without_a_question() {
    for closed in [SHOP, PAY] {
        let mut desk = shop(Vec::new());
        told(&desk, "pay.example.net");
        desk.caller.layers[0].rules.push(Rule { answer: Answer::Never, ..allows("no", None, site(closed)) });
        let steps = act(&desk, Said::Once, &[("click", "Bold", "")]);
        assert!(steps.asked.is_empty() && steps.out.failed, "{closed}: {:?}", steps.asked());
        assert!(desk.record().is_empty());
        let part = look(&desk, Said::Once, Some("pay.example.net"));
        assert!(part.asked.is_empty() && !part.out.text.contains("\"Bold\""), "{closed}: {}", part.out.text);
    }
}

/// Not even whether the part is still there.
#[test]
fn a_never_says_the_same_of_a_part_that_is_gone() {
    let hears = |gone: bool| {
        let mut desk = shop(Vec::new());
        told(&desk, "pay.example.net");
        desk.caller.layers[0].rules.push(Rule { answer: Answer::Never, ..allows("no", None, site(PAY)) });
        if gone {
            desk.fake.world().apps[0].widgets.truncate(3);
        }
        let heard = act(&desk, Said::Once, &[("click", "Bold", "")]);
        assert!(
            heard.asked.is_empty() && matches!(heard.out.receipts[0], Receipt::Refused(_)),
            "{}",
            heard.out.text
        );
        heard.out.text
    };
    assert_eq!(hears(true), hears(false));
}

/// What is there by then can look the same. The yes was to the one that the agent was told of.
#[test]
fn what_only_looks_like_it_isnt_used() {
    type Change = fn(&mut FakeApp);
    let changes: [Change; 4] = [
        // Gone.
        |app| app.widgets.truncate(4),
        // Another in its place.
        |app| app.widgets[4].control.id = Id(1500),
        // With another name.
        |app| app.widgets[4].control.label = "Send".into(),
        // The whole part from yet another website.
        |app| app.widgets[4].control.place = place(&[FERRIES, SHOP]),
    ];
    for (n, change) in changes.into_iter().enumerate() {
        let mut said_no = Vec::new();
        for (said, meanwhile) in [(Said::No, OWN), (Said::Once, OWN), (Said::Once, PART)] {
            let desk = shop(Vec::new());
            told(&desk, "pay.example.net");
            let says = |question: &Question| {
                if question.what == meanwhile {
                    change(&mut desk.fake.world().apps[0]);
                }
                said
            };
            let heard = act_as(&desk, &says, &[("click", "Bold", "")]);
            assert_eq!(heard.asked()[0], OWN, "{n}");
            assert!(heard.out.failed && desk.record().is_empty(), "{n}: {}", heard.out.text);
            if said == Said::Once {
                assert!(heard.asked().contains(&meanwhile), "{n}: {:?}", heard.asked());
                assert!(heard.out.text.contains("The window changed while"), "{n}: {}", heard.out.text);
            } else {
                // And that it had changed before says nothing either.
                let again = act(&desk, said, &[("click", "Bold", "")]);
                assert_eq!(again.asked(), [OWN], "{n}");
                said_no.extend([heard.out.text, again.out.text]);
            }
        }
        assert_eq!(said_no[0], said_no[1], "{n}");
    }
}

/// One by the same name on the page around, which is open, is another one.
#[test]
fn a_button_of_that_name_on_the_page_around_isnt_used_instead() {
    for (knows_both, said) in [(false, Said::No), (false, Said::Once), (true, Said::No), (true, Said::Once)] {
        let mut desk = shop(Vec::new());
        told(&desk, "pay.example.net");
        desk.caller.kept.push(allows("shop", None, site(SHOP)));
        let mut other = button("Bold", &[SHOP]);
        other.control.id = Id(1600);
        desk.fake.world().apps[0].widgets.push(other);
        let line = knows_both.then(|| look(&desk, Said::No, None).out.text);
        let heard = act(&desk, said, &[("click", "Bold", "")]);
        assert_eq!(heard.asked(), if knows_both { vec![] } else { vec![PART] }, "{}", heard.out.text);
        assert!(heard.out.failed && desk.record().is_empty(), "{}", heard.out.text);
        let why = match (knows_both, said) {
            (true, _) => "in a part of the page that isn't shown now",
            (false, Said::Once) => "2 controls have that label",
            _ => "The person",
        };
        assert!(heard.out.text.contains(why), "{}", heard.out.text);
        // Its ref says which one is meant.
        if let Some(text) = line {
            let line = text.lines().find(|l| l.contains("\"Bold\"")).unwrap();
            let number = line.trim().trim_start_matches('[').split(']').next().unwrap();
            let heard = act(&desk, Said::No, &[("click", number, "")]);
            assert!(heard.asked.is_empty() && !heard.out.failed, "{}", heard.out.text);
            assert_eq!(desk.record(), ["Bold"]);
        }
    }
}

/// Each is asked about by itself, and says all that it lies in.
#[test]
fn of_three_in_one_another_each_is_asked_about_from_the_outside_in() {
    let desk = shop(vec![button("Italic", &[FERRIES, PAY, SHOP])]);
    told(&desk, "pay.example.net");
    let third = asks("ferries.example.net", "pay.example.net in example.com");
    let seen = look(&desk, Said::Once, Some("ferries.example.net"));
    assert_eq!(seen.asked(), [OWN, PART, &third], "{}", seen.out.text);
    let done = act(&desk, Said::Once, &[("click", "Italic", ""), ("click", "Bold", "")]);
    assert_eq!(done.asked(), [OWN, PART, &third], "{}", done.out.text);
    assert_eq!(desk.record(), ["Italic", "Bold"]);
}

/// Nobody can agree to what they weren't shown, and a window shows only so much. Two of the longest names fit.
#[test]
fn a_part_in_more_pages_than_a_question_can_name_is_refused() {
    let [a, b, c] = ["a", "b", "c"].map(|x| format!("{0}.{0}.{0}.example.com", x.repeat(60)));
    let [outer, middle, inner] = [&a, &b, &c].map(|host| format!("https://{host}/"));
    let desk = browser(vec![
        w(Role::Window, "Shop"),
        text("the page", &[&outer]),
        text("a part", &[&middle, &outer]),
        button("Bold", &[&inner, &middle, &outer]),
    ]);
    let _ = look(&desk, Said::Once, None);
    let two = [format!("open and use {a}"), asks(&b, &a)];
    let seen = look(&desk, Said::Once, Some(&b));
    assert_eq!(seen.asked(), two);
    assert!(seen.out.text.contains("a part"), "{}", seen.out.text);
    let seen = look(&desk, Said::Once, Some(&c));
    assert_eq!(seen.asked(), two);
    assert!(seen.out.failed && seen.out.text.contains("so nobody was asked"), "{}", seen.out.text);
}

/// A window cuts what is longer than 1000 characters.
#[test]
fn the_longest_question_about_a_part_is_shown_whole() {
    let long = |x: &str| format!("{0}.{0}.{0}.{1}.example.com", x.repeat(60), x.repeat(58));
    let (outer, middle, inner) = (format!("{}.example.com", "a".repeat(60)), long("b"), long("c"));
    assert_eq!(inner.len(), 253);
    let [a, b, c] = [&outer, &middle, &inner].map(|host| format!("https://{host}/"));
    let widgets = vec![
        w(Role::Window, "Shop"),
        text("the page", &[&a]),
        text("a part", &[&b, &a]),
        button("Bold", &[&c, &b, &a]),
    ];
    let desk = browser(widgets);
    let _ = look(&desk, Said::Once, None);
    let _ = look(&desk, Said::Once, Some(&middle));
    let seen = look(&desk, Said::Once, Some(&inner));
    let last = seen.asked.last().unwrap();
    assert_eq!(last.what, format!("open and use {inner} in {middle} in {outer}"));
    let whole = last.told(true, true);
    assert!(whole.ends_with(&format!("A longer yes is for {inner} everywhere")), "{whole}");
    assert!((900..1000).contains(&whole.chars().count()), "{}", whole.chars().count());
}

/// The same website in pages of two others is two parts, and a yes for once is to one of them.
#[test]
fn a_yes_for_once_to_a_part_isnt_one_to_its_website_elsewhere() {
    let more = vec![on(w(Role::Page, "Ferries"), &[FERRIES]), button("Italic", &[PAY, FERRIES])];
    let mut desk = shop(more);
    desk.caller.kept = [SHOP, FERRIES, PAY].map(|at| allows(at, None, site(at))).to_vec();
    assert!(look(&desk, Said::No, None).asked.is_empty());
    desk.caller.kept.pop();
    let other = asks("pay.example.net", "ferries.example.net");
    for (steps, asked) in [(&["Bold", "Bold"], &[PART][..]), (&["Bold", "Italic"], &[PART, &other])] {
        let heard = act(&desk, Said::Once, &steps.map(|name| ("click", name, "")));
        assert_eq!(heard.asked(), asked, "{}", heard.out.text);
        assert!(!heard.out.failed, "{}", heard.out.text);
    }
}

#[test]
fn an_agent_hears_how_to_find_what_is_in_a_part() {
    let hint = "look with that part's name as the `filter` first";
    for (shop_open, part_open) in [(false, false), (true, false), (true, true)] {
        let mut desk = shop(Vec::new());
        desk.caller.kept.extend(shop_open.then(|| allows("shop", None, site(SHOP))));
        desk.caller.kept.extend(part_open.then(|| allows("pay", None, site(PAY))));
        let mut said = Vec::new();
        for (target, step) in [
            ("Bold", ("click", "Bold", "")),
            ("Nothing", ("click", "Nothing", "")),
            ("Bold", ("wait", "Bold", "1")),
            ("Nothing", ("wait", "Nothing", "1")),
        ] {
            if part_open && target == "Bold" {
                continue;
            }
            let out = act(&desk, Said::No, &[step]).out;
            assert!(matches!(out.receipts[0], Receipt::Failed(_) | Receipt::Refused(_)), "{}", out.text);
            assert_eq!(out.text.contains(hint), shop_open && !part_open, "{}", out.text);
            said.push(out.text.replace(target, "it"));
        }
        // The same whether it is there or not.
        assert!(part_open || said[0] == said[1] && said[2] == said[3], "{said:?}");
    }
}

#[test]
fn what_a_yes_opened_already_is_no_question_any_more() {
    let desk = shop(Vec::new());
    let view = View { controls: desk.fake.world().apps[0].controls(), ..View::default() };
    let app = desk.fake.world().apps[0].app.clone();
    let bold = view.controls.iter().find(|c| c.label == "Bold").unwrap().clone();
    let case = common::case(app, Action::Press(bold), &view);
    let mut table = Table::new(common::here(), Vec::new());
    let guard = Guard::default();
    let Verdict::Ask(question) = guard.judge(&table, case, None) else { panic!("not asked") };
    let person = Reads(&|_| Said::Once, Mutex::default());
    assert!(guard.ask(&person, &mut table, question.clone(), &|| false).is_ok());
    let again = guard.ask(&person, &mut table, question, &|| false);
    assert!(again.unwrap_err().starts_with("The window changed"));
    assert_eq!(person.1.lock().unwrap().len(), 1);
}
