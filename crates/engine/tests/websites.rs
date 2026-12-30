//! Until there is a yes for a website, an agent hears its name and nothing else.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;
use std::sync::atomic::Ordering;

use common::{Desk, allows, confirmed};
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use hands::fake::{FakeApp, Widget, w};
use hands::{Kind, Place, Role, Site};
use serde_json::{Value, json};

const BANK: &str = "https://bank.example.org/";
const SHOP: &str = "https://example.com/";
const FERRIES: &str = "https://ferries.example.net/";

/// Says this to every question.
struct Says(Said, Mutex<Vec<Question>>);

impl Ask for Says {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

fn says(said: Said) -> Says {
    Says(said, Mutex::default())
}

/// A browser on a page of a bank, which says "secret" wherever a page or a browser can say something.
fn bank() -> Desk {
    let mut tab = w(Role::Tab, "secret balance");
    tab.control.selected = true;
    let widgets = vec![
        w(Role::Window, "secret balance – Browser"),
        tab,
        w(Role::Field, "Address").holds("bank.example.org/secret"),
        w(Role::Row, "secret from the history"),
        w(Role::Page, "secret balance").at(BANK),
        w(Role::Text, "").at(BANK).holds("Your secret balance is 12"),
        w(Role::Button, "Show secret").at(BANK),
        w(Role::Checkbox, "Remind me of the secret").at(BANK),
    ];
    let mut app = FakeApp::new(1, "App", widgets);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::here();
    desk
}

fn site(address: &str) -> Where {
    let place = Place::page(address, None);
    Where::Site(place.sites()[0].clone())
}

fn asked(desk: &Desk) -> Vec<String> {
    desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect()
}

#[test]
fn without_a_yes_there_is_only_the_name() {
    let desk = bank();
    let out = desk.engine.look(&desk.call(), Some("App"), None, None);
    assert!(out.failed && !out.text.contains("secret"), "{}", out.text);
    assert!(out.text.contains("bank.example.org"), "{}", out.text);
    assert_eq!(asked(&desk), ["open and use bank.example.org"]);
    // Whatever a step asks for, its receipt says nothing of the page either: not whether it is there.
    let steps = |target: &str| {
        [
            json!({"do": "click", "target": target}),
            json!({"do": "wait", "target": target, "seconds": 1}),
            json!({"do": "read", "target": target}),
            json!({"do": "type", "target": target, "text": "x"}),
        ]
    };
    for (there, absent) in steps("Show secret").into_iter().zip(steps("Show nothing")) {
        let hears = |step: Value, target: &str| {
            let desk = bank();
            let out = desk.act("App", &json!([step]));
            assert!(confirmed(&out) == 0 && desk.record().is_empty(), "{}", out.text);
            out.text.replace(target, "it")
        };
        let (there, absent) = (hears(there, "Show secret"), hears(absent, "Show nothing"));
        assert!(!there.contains("secret"), "{there}");
        assert_eq!(there, absent);
    }
}

#[test]
fn a_yes_opens_the_page_and_no_other() {
    let desk = bank();
    desk.person.yes.store(true, Ordering::SeqCst);
    let text = desk.look("App");
    assert!(text.contains("Your secret balance is 12") && text.contains("Show secret"), "{text}");
    // What the browser keeps of other pages isn't part of it.
    assert!(!text.contains("history"), "{text}");
    // Once is for one call.
    let _ = desk.look("App");
    assert_eq!(asked(&desk).len(), 2);
}

#[test]
fn a_frame_of_another_website_is_asked_for_by_its_name() {
    let mut app = FakeApp::new(
        1,
        "App",
        vec![
            w(Role::Window, "Shop"),
            w(Role::Page, "Shop").at(SHOP),
            w(Role::Button, "Next page").at(SHOP),
            w(Role::Page, "secret card").framed(BANK, SHOP),
            w(Role::Field, "secret number").framed(BANK, SHOP),
        ],
    );
    app.app.kind = Kind::Browser;
    let desk = Desk::new(vec![app]);
    let text = desk.look("App");
    assert!(text.contains("Next page") && !text.contains("secret"), "{text}");
    assert!(text.contains("hasn't allowed it yet: bank.example.org"), "{text}");
    assert!(asked(&desk).is_empty());
    desk.person.yes.store(true, Ordering::SeqCst);
    let out = desk.engine.look(&desk.call(), Some("App"), None, Some("bank.example.org"));
    let part = "open and use bank.example.org in example.com. Any longer yes is for bank.example.org anywhere, and not only there";
    assert_eq!(asked(&desk), [part]);
    assert!(!out.text.contains("hasn't allowed"), "{}", out.text);
    // Once ends with that call, so what is in it is told right away. The page around it was there before.
    assert!(out.text.contains("secret number") && !out.text.contains("Next page"), "{}", out.text);
}

const UNTOLD: &str = "a website that can't be told";
const PARTS: &str =
    ", and all parts of its page whose website can't be told (they may be its own or from elsewhere)";

/// Two websites that are open, and more in them.
fn open_ones(more: Vec<Widget>) -> Desk {
    let pages = vec![
        w(Role::Window, "Shop"),
        w(Role::Page, "Shop").at(SHOP),
        w(Role::Button, "Next page").at(SHOP),
        w(Role::Page, "Ferries").at(FERRIES),
        w(Role::Button, "Timetable").at(FERRIES),
    ];
    let mut app = FakeApp::new(1, "App", pages.into_iter().chain(more).collect());
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller.layers[0].rules.push(allows("ferries", None, site(FERRIES)));
    desk
}

/// What a frame holds, as some browsers tell it where nobody knows whose it is: without the frame itself.
fn part(address: &str, around: &str, holds: &str) -> Widget {
    w(Role::Text, "").framed(address, around).holds(holds)
}

#[test]
fn a_yes_for_a_frame_tells_that_one_and_no_other() {
    let page = w(Role::Page, "").framed("about:blank", SHOP);
    let one = [page, part("about:blank", SHOP, "first secret")];
    let every = format!("open and use every part of example.com on {UNTOLD}");
    // A website that is closed, and a part that can't be told in another page. Going by the name both would be told.
    for (more, both) in [
        (part(BANK, SHOP, "second secret"), false),
        (part("about:blank", FERRIES, "second secret"), false),
        // Nothing tells this one from the first, so the question is about every one.
        (part("about:blank", SHOP, "second secret"), true),
    ] {
        for first in [&one[..], &one[1..]] {
            let desk = open_ones([first, std::slice::from_ref(&more)].concat());
            desk.person.yes.store(true, Ordering::SeqCst);
            let text = desk.engine.look(&desk.call(), Some("App"), None, Some(UNTOLD)).text;
            assert_eq!(asked(&desk), [every.as_str()]);
            assert!(text.contains("first secret") && !text.contains("Next page"), "{text}");
            assert_eq!(text.contains("second secret"), both, "{text}");
        }
    }
}

#[test]
fn after_a_no_to_a_frame_nothing_is_told_and_it_is_asked_again() {
    let desk = open_ones(vec![part(BANK, SHOP, "secret")]);
    for questions in 1..3 {
        let out = desk.engine.look(&desk.call(), Some("App"), None, Some("bank.example.org"));
        assert!(!out.text.contains("secret"), "{}", out.text);
        assert_eq!(asked(&desk).len(), questions);
    }
}

#[test]
fn a_windows_own_page_that_is_named_is_told_as_without_a_name() {
    let looks = |filter: Option<&str>| {
        let desk = bank();
        desk.person.yes.store(true, Ordering::SeqCst);
        desk.engine.look(&desk.call(), Some("App"), None, filter).text
    };
    let named = looks(Some("bank.example.org"));
    assert!(named.contains("Your secret balance is 12"), "{named}");
    assert_eq!(named, looks(None));
}

/// A browser can show a PDF by itself outside of any page. An agent that was told the name looks with it.
#[test]
fn a_window_without_a_page_is_told_whole_after_a_yes() {
    let mut app =
        FakeApp::new(1, "App", vec![w(Role::Window, "Paper"), w(Role::Text, "").holds("Inner paper")]);
    app.app.kind = Kind::Browser;
    let desk = Desk::new(vec![app]);
    let look = || desk.engine.look(&desk.call(), Some("App"), None, Some(UNTOLD)).text;
    assert!(!look().contains("Inner paper"));
    desk.person.yes.store(true, Ordering::SeqCst);
    for questions in 2..4 {
        let text = look();
        assert!(text.contains("Inner paper"), "{text}");
        assert_eq!(asked(&desk), vec![format!("open and use {UNTOLD}{PARTS}"); questions]);
    }
}

/// Says yes, and meanwhile the frame has gone to another website.
struct Moves<'a>(&'a Desk);

impl Ask for Moves<'_> {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        let there = part("https://pay.example.net/", SHOP, "").control.place;
        self.0.fake.world().apps[0].widgets.last_mut().unwrap().control.place = there;
        Said::Once
    }
}

#[test]
fn a_frame_that_went_elsewhere_while_they_read_is_not_there_any_more() {
    let desk = open_ones(vec![part(BANK, SHOP, "secret")]);
    let call = Call { person: &Moves(&desk), ..desk.call() };
    let out = desk.engine.look(&call, Some("App"), None, Some("bank.example.org"));
    assert!(out.failed && out.text.contains("That page isn't told now"), "{}", out.text);
    assert!(!out.text.contains("secret"), "{}", out.text);
}

#[test]
fn a_never_is_not_asked_about() {
    for level in [Level::Ask, Level::Full] {
        let mut desk = bank();
        desk.person.yes.store(true, Ordering::SeqCst);
        desk.caller = Caller::at(level);
        let never = Rule { answer: Answer::Never, ..allows("bank", None, site(BANK)) };
        desk.caller.layers[0].rules = vec![never, allows("app", None, Where::AnyApp)];
        // Kept from before the rule was made.
        desk.caller.kept = vec![allows("kept", None, site(BANK))];
        let out = desk.engine.look(&desk.call(), Some("App"), None, None);
        assert!(!out.text.contains("secret balance") && !out.text.contains("Show secret"), "{}", out.text);
        assert!(out.text.contains("Not shown, and not allowed: bank.example.org."), "{}", out.text);
        let out = desk.does(&[("click", "Show secret", "")]);
        assert!(out.failed && !out.text.contains("secret balance"), "{}", out.text);
        assert!(asked(&desk).is_empty() && desk.record().is_empty());
    }
}

#[test]
fn an_always_is_a_rule_and_comes_back_with_its_name() {
    let mut desk = bank();
    let person = says(Said::Always);
    let look =
        |desk: &Desk| desk.engine.look(&Call { person: &person, ..desk.call() }, Some("App"), None, None);
    let first = look(&desk);
    assert!(
        first.used.keys().all(|id| id == "here")
            && first.ruled.iter().any(|r| r.by.iter().any(|by| by.id == "person")),
        "{:?}",
        first.ruled
    );
    let rule = person.1.lock().unwrap()[0].always.clone().unwrap();
    assert_eq!((rule.what, &rule.place, &rule.control), (None, &Some(site(BANK)), &None));
    desk.caller.kept = vec![Rule { id: "cr-1".into(), times: Some(1), ..rule }];
    let second = look(&desk);
    assert!(!second.failed, "{}", second.text);
    assert_eq!(second.used.get("cr-1"), Some(&1));
    assert_eq!(person.1.lock().unwrap().len(), 1);
}

#[test]
fn for_this_job_is_for_this_job() {
    let mut desk = bank();
    let person = says(Said::Job);
    for (job, questions) in
        [(Some("a"), 1), (Some("a"), 1), (Some("b"), 2), (Some("a"), 2), (None, 3), (None, 4)]
    {
        desk.caller.job = job.map(str::to_owned);
        let out = desk.engine.look(&Call { person: &person, ..desk.call() }, Some("App"), None, None);
        assert!(!out.failed, "{}", out.text);
        assert_eq!(person.1.lock().unwrap().len(), questions, "{job:?}");
        // It never leaves this computer's memory as one of theirs.
        assert!(out.used.keys().all(|id| id == "here"));
    }
}

/// "Add contact" asks once for ten contacts, and only that button, there.
#[test]
fn for_this_job_whatever_is_filled_in() {
    let mut desk = Desk::new(vec![hands::fake::apps::contacts(1)]);
    desk.caller.job = Some("a".into());
    let person = says(Said::Job);
    for (name, email) in
        [("Ana", "ana@example.com"), ("Ben", "ben@example.com"), ("Cleo", "cleo@example.com")]
    {
        let steps = [("type", "Name", name), ("type", "Email", email), ("click", "Add contact", "")];
        let steps: Value = steps.into_iter().map(common::step).collect();
        let app = desk.fake.world().apps[0].app.name.clone();
        let out = desk.engine.act(&Call { person: &person, ..desk.call() }, &app, &steps);
        assert!(!out.failed, "{}", out.text);
    }
    let asked = person.1.lock().unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].for_job.as_ref().unwrap().what, Some(What::Unclear));
}

/// "Only these" is a never for every website and an allow for some.
#[test]
fn only_these_websites() {
    let mut desk = bank();
    let never = Rule { answer: Answer::Never, ..allows("others", None, Where::AnySite) };
    desk.caller = Caller::at(Level::Full);
    desk.caller.layers[0].rules = vec![never, allows("bank", None, site(BANK))];
    let out = desk.engine.look(&desk.call(), Some("App"), None, None);
    assert!(out.text.contains("Show secret") && !out.text.contains("history"), "{}", out.text);
    assert!(out.used.contains_key("bank"), "{:?}", out.used);
    desk.caller.layers[0].rules[1].place = Some(Where::Site(Site::Host("example.org".into())));
    let out = desk.engine.look(&desk.call(), Some("App"), None, None);
    assert!(!out.text.contains("Show secret"), "{}", out.text);
    assert!(asked(&desk).is_empty());
}
