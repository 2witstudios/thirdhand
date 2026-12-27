//! What a seventh review found, by reading the table of rules and what stands around it.
#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "attack_seventh/again.rs"]
mod again;
mod common;
#[path = "attack_seventh/hidden.rs"]
mod hidden;

use std::sync::Mutex;
use std::sync::atomic::Ordering;

use common::{Desk, allows, confirmed};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Layer, Level, Rule, What, Where};
use engine::{Call, Outcome};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role, Site};
use serde_json::{Value, json};

const BANK: &str = "https://bank.example.org/";
const SHOP: &str = "https://example.com/";

fn site(host: &str) -> Where {
    Where::Site(Site::Host(host.into()))
}

fn rule(id: &str, answer: Answer, what: Option<What>, place: Option<Where>) -> Rule {
    Rule { answer, place, ..allows(id, what, Where::AnyApp) }
}

fn did(what: &str) -> Vec<Does> {
    vec![Does::Record(what.into())]
}

/// An app of this kind, for an agent at Full with these rules.
fn app(kind: Kind, widgets: Vec<Widget>, rules: Vec<Rule>) -> Desk {
    let mut app = FakeApp::new(1, "App", [vec![w(Role::Window, "Window")], widgets].concat());
    app.app.kind = kind;
    let mut desk = Desk::new(vec![app]);
    desk.caller = Caller::at(Level::Full);
    desk.caller.layers[0].rules = rules;
    desk
}

/// A browser on a bank, with an address field.
fn bank(mut more: Vec<Widget>, rules: Vec<Rule>) -> Desk {
    let mut all = vec![
        w(Role::Field, "Address").holds("bank.example.org/account?key=hunter2").does(did("went")),
        w(Role::Page, "secret balance").at(BANK),
        w(Role::Field, "Search the bank").at(BANK),
    ];
    all.append(&mut more);
    app(Kind::Browser, all, rules)
}

fn never(what: Option<What>, place: Option<Where>) -> Rule {
    rule("never", Answer::Never, what, place)
}

/// Whether something was done to the app that it noted.
fn ran(desk: &Desk) -> bool {
    !desk.record().is_empty()
}

fn cursor(desk: &Desk, widget: u64) {
    let mut world = desk.fake.world();
    let id = world.apps[0].id(widget);
    world.apps[0].focus = Some(id);
}

struct Says(Said, Mutex<Vec<Question>>);

impl Ask for Says {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

fn act(desk: &Desk, person: &Says, steps: &Value) -> Outcome {
    desk.engine.act(&Call { person, ..desk.call() }, "App", steps)
}

#[test]
fn a_mark_only_ever_adds() {
    for answer in [Answer::Never, Answer::Ask] {
        let rules = vec![rule("change", answer, Some(What::Change), None)];
        let desk = app(Kind::Ordinary, vec![w(Role::Field, "Name")], rules);
        for risky in [false, true] {
            let out =
                desk.act("App", &json!([{"do": "type", "target": "Name", "text": "x", "risky": risky}]));
            assert!(confirmed(&out) == 0, "{answer:?} {risky}: {}", out.text);
        }
    }
}

#[test]
fn a_never_holds_for_where_an_address_leads() {
    let to_bank = |rules: Vec<Rule>, address: &str, risky: bool| {
        let widgets = vec![
            w(Role::Field, "Address").does(did("went")),
            w(Role::Page, "Shop").at(SHOP),
            w(Role::Button, "Zorp").at(SHOP),
        ];
        let desk = app(Kind::Browser, widgets, rules);
        desk.does(&[("type", "Address", address)]);
        cursor(&desk, 2);
        let out = desk.act("App", &json!([{"do": "press", "target": "return", "risky": risky}]));
        (out.text.contains("REFUSED"), out.text)
    };
    let bank = || vec![never(None, Some(site("bank.example.org")))];
    for risky in [false, true] {
        for address in
            ["bank.example.org/?d=secret", "Bank.Example.org/?d=secret", "HTTPS://bank.example.org"]
        {
            let (refused, text) = to_bank(bank(), address, risky);
            assert!(refused, "{address}: {text}");
        }
        assert!(!to_bank(bank(), "example.net", risky).0);
    }
    // "Only these": what can't be told is none of them.
    let these = || vec![never(None, Some(Where::AnySite)), allows("shop", None, site("example.com"))];
    for address in
        ["evil.example.net", "Evil.example.net", "127.1", "what is new", "evil.example.net\\@example.com"]
    {
        let (refused, text) = to_bank(these(), address, false);
        assert!(refused, "{address}: {text}");
    }
    assert!(!to_bank(these(), "Example.com/cart", false).0);
}

#[test]
fn the_button_beside_an_address_goes_there() {
    for (address, goes) in [("bank.example.org/?d=secret", false), ("example.net", true)] {
        let widgets = vec![
            w(Role::Field, "Address"),
            w(Role::Button, "Go").does(did("went")),
            w(Role::Page, "Shop").at(SHOP),
        ];
        let desk = app(Kind::Browser, widgets, vec![never(None, Some(site("bank.example.org")))]);
        let out = desk.does(&[("type", "Address", address), ("click", "Go", "")]);
        assert_eq!(ran(&desk), goes, "{}", out.text);
    }
}

/// A yes to opening an app for the whole job is kept like any other.
#[test]
fn opening_an_app_is_one_question() {
    let mut desk = app(Kind::Ordinary, vec![w(Role::Button, "Zorp")], Vec::new());
    desk.caller = Caller { job: Some("a".into()), ..Caller::at(Level::Ask) };
    desk.caller.layers[0].rules =
        vec![rule("change", Answer::Ask, Some(What::Change), None), allows("app", None, Where::AnyApp)];
    let person = Says(Said::Job, Mutex::default());
    for _ in 0..2 {
        desk.fake.world().apps[0].app.running = false;
        let out = desk.engine.look(&Call { person: &person, ..desk.call() }, Some("App"), None, None);
        assert!(!out.failed, "{}", out.text);
    }
    // Once each time: "ask" for changing anything is a rule somebody wrote, and a question never makes one for a whole
    // kind of step.
    assert_eq!(person.1.lock().unwrap().len(), 2);
}

/// What a browser does with the page it shows, it does on that page's website.
#[test]
fn a_browsers_own_buttons_and_menus_are_about_its_page() {
    let share = || vec![w(Role::Button, "Share").does(did("shared"))];
    for rules in [
        vec![never(None, Some(site("bank.example.org")))],
        vec![never(Some(What::Share), Some(site("bank.example.org")))],
    ] {
        let desk = bank(share(), rules);
        for steps in [
            json!([{"do": "click", "target": "Address"}, {"do": "menu", "target": "File > Share"}]),
            json!([{"do": "click", "target": "Share"}]),
        ] {
            {
                let mut world = desk.fake.world();
                let app = world.apps[0].clone();
                world.apps[0] = app.item("File > Share", "", did("shared"), false);
            }
            let out = desk.act("App", &steps);
            assert!(out.failed && !ran(&desk), "{}", out.text);
        }
    }
}

#[test]
fn a_file_goes_to_the_website_behind_the_dialog() {
    let mut open = w(Role::Button, "Open").does(did("uploaded"));
    open.control.depth = 2;
    let mut row = w(Role::Row, "cv.pdf");
    row.control.depth = 2;
    let mut dialog = w(Role::Dialog, "Choose a file");
    dialog.control.depth = 1;
    let widgets =
        |address: &str| vec![w(Role::Page, "Form").at(address), dialog.clone(), row.clone(), open.clone()];
    let rules = || vec![never(Some(What::Upload), Some(site("bank.example.org")))];
    let desk = app(Kind::Browser, widgets(BANK), rules());
    let out = desk.does(&[("click", "Open", "")]);
    assert!(out.failed && !ran(&desk), "{}", out.text);
    let desk = app(Kind::Browser, widgets(SHOP), rules());
    let out = desk.does(&[("click", "cv.pdf", ""), ("click", "Open", "")]);
    assert!(ran(&desk), "{}", out.text);
}

/// Return does what one of the page's buttons does.
#[test]
fn return_in_a_form_is_what_its_buttons_are() {
    for (button, rule) in [
        ("Pay now", never(Some(What::Pay), None)),
        ("Delete account", never(Some(What::Delete), None)),
        ("Zorp", Rule { control: Some("Zorp".into()), ..never(Some(What::Send), Some(site("example.com"))) }),
    ] {
        for field in [w(Role::Field, "Name"), w(Role::Checkbox, "I agree")] {
            let widgets = vec![
                w(Role::Page, "Form").at(SHOP),
                field.clone().at(SHOP),
                w(Role::Button, button).at(SHOP),
            ];
            let desk = app(Kind::Browser, widgets, vec![rule.clone()]);
            cursor(&desk, 3);
            let out = desk.does(&[("press", "return", "")]);
            assert!(out.text.contains("REFUSED"), "{button}: {}", out.text);
        }
    }
}

#[test]
fn an_always_is_for_the_names_that_were_shown_and_never_beside_a_sum() {
    let asks = |sum: &str, guest: &str, kept: Vec<Rule>| {
        let widgets =
            vec![w(Role::Row, sum), w(Role::Button, guest), w(Role::Button, "Zorp").does(did("zorp"))];
        let mut desk = app(Kind::Ordinary, widgets, Vec::new());
        desk.caller = Caller { kept, ..common::here() };
        let person = Says(Said::Always, Mutex::default());
        act(&desk, &person, &json!([{"do": "click", "target": "Zorp"}]));
        person.1.into_inner().unwrap()
    };
    let sum = asks("Total · $49", "Ana Silva", Vec::new());
    assert!(sum.len() == 1 && sum[0].always.is_none() && sum[0].never.is_some(), "{sum:?}");
    let first = asks("Total · 49", "Ana Silva", Vec::new());
    let kept: Vec<Rule> = first.iter().filter_map(|q| q.always.clone()).collect();
    assert_eq!((first.len(), kept.len()), (1, 1));
    assert_eq!(asks("Total · 49", "Ana Silva", kept.clone()).len(), 0);
    assert_eq!(asks("Total · $49", "Ana Silva", kept.clone()).len(), 1);
    assert_eq!(asks("Total · 49", "Ben Moss", kept).len(), 1);
}

/// "For this job" is for a website, an app or one button, and never for what is somebody else's too.
#[test]
fn no_job_covers_sending_and_the_like() {
    for name in ["Send", "Delete", "Pay now", "Publish", "Install", "Share", "Upload"] {
        let mut desk = app(Kind::Ordinary, vec![w(Role::Button, name)], Vec::new());
        desk.caller = Caller { job: Some("a".into()), ..common::here() };
        let person = Says(Said::Job, Mutex::default());
        for _ in 0..2 {
            act(&desk, &person, &json!([{"do": "click", "target": name}]));
        }
        let asked = person.1.into_inner().unwrap();
        assert!(asked.len() == 2 && asked.iter().all(|q| q.for_job.is_none()), "{name}: {asked:?}");
    }
}

/// Whatever let a part of a step through is named, whoever agreed to the rest.
#[test]
fn a_rule_that_counts_is_named_beside_the_persons_yes() {
    let once = |what| Rule { times: Some(1), ..allows("once", Some(what), Where::App("test.app".into())) };
    let mut desk =
        app(Kind::Ordinary, vec![w(Role::Button, "Delete and send"), w(Role::Button, "Delete")], Vec::new());
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.caller = Caller { kept: vec![once(What::Delete)], ..common::here() };
    let out = desk.does(&[("click", "Delete and send", ""), ("click", "Delete", "")]);
    assert_eq!(out.used.get("once"), Some(&1), "{:?}", out.ruled);
    assert_eq!(desk.person.asked.lock().unwrap().len(), 2, "it is used up");
}

#[test]
fn coming_in_front_goes_by_the_rules_and_says_so() {
    let asks = || rule("front", Answer::Ask, Some(What::Front), None);
    let desk = app(Kind::Ordinary, vec![w(Role::Button, "Zorp")], vec![asks()]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk.fake.pass(std::time::Duration::from_secs(5));
    let out = desk.act("App", &json!([{"do": "front"}]));
    assert!(confirmed(&out) == 1, "{}", out.text);
    let mut desk = app(Kind::Ordinary, vec![w(Role::Button, "Zorp")], vec![asks()]);
    let once = allows("once", Some(What::Front), Where::App("test.app".into()));
    desk.caller.kept = vec![Rule { times: Some(1), ..once }];
    desk.fake.pass(std::time::Duration::from_secs(5));
    let out = desk.act("App", &json!([{"do": "front"}, {"do": "front"}]));
    assert_eq!(out.used.get("once"), Some(&1), "{:?}", out.ruled);
    assert!(confirmed(&out) == 1 && out.text.contains("REFUSED"), "{}", out.text);
}

#[test]
fn a_never_that_hides_a_page_is_in_the_log() {
    let desk = bank(Vec::new(), vec![never(None, Some(site("bank.example.org")))]);
    let out = desk.engine.look(&desk.call(), Some("App"), None, None);
    assert!(
        out.ruled.iter().any(|r| !r.allowed && r.by.iter().any(|by| by.id == "never")),
        "{:?}",
        out.ruled
    );
    assert_eq!(out.used.get("never"), Some(&1));
}

/// Two questions, one after the other: for the website, and for the step.
#[test]
fn a_website_is_asked_for_before_what_is_done_there() {
    let mut desk = app(
        Kind::Browser,
        vec![w(Role::Page, "Shop").at(SHOP), w(Role::Button, "Zorp").at(SHOP).does(did("zorp"))],
        Vec::new(),
    );
    desk.caller = common::here();
    desk.person.yes.store(true, Ordering::SeqCst);
    cursor(&desk, 3);
    let out = desk.does(&[("press", "space", "")]);
    let asked = desk.person.asked.lock().unwrap();
    assert!(
        asked.len() == 2 && asked[0].what == "open and use example.com" && ran(&desk),
        "{asked:?} {}",
        out.text
    );
    assert!(asked.iter().all(|q| q.always.is_some()), "{asked:?}");
}

/// The answer may be another one by the time the person has said yes.
#[test]
fn an_app_that_is_closed_meanwhile_stays_closed() {
    struct Late<'a>(&'a hands::fake::Fake);
    impl Ask for Late<'_> {
        fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
            self.0.pass(std::time::Duration::from_secs(10));
            Said::Once
        }
    }
    let mut desk = app(Kind::Ordinary, vec![w(Role::Text, "secret")], Vec::new());
    let here = Where::App("test.app".into());
    let ends = Rule { until: Some(5), ..allows("ends", None, here.clone()) };
    desk.caller.layers[0].rules = vec![ends, never(None, Some(Where::AnyApp))];
    let asks = vec![rule("asks", Answer::Ask, None, Some(here))];
    desk.caller.layers.push(Layer { name: "role".into(), level: Level::Full, rules: asks });
    let person = Late(&desk.fake);
    let out = desk.engine.look(&Call { person: &person, ..desk.call() }, Some("App"), None, None);
    assert!(out.failed && !out.text.contains("secret"), "{}", out.text);
}
