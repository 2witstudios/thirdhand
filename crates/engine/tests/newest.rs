//! What comes with the person's answer holds from then on, whatever they answered and wherever it was asked.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Desk, allows};
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Rule, What, Where};
use hands::fake::{FakeApp, apps, w};
use hands::{Kind, Place, Role};
use serde_json::json;

/// Says this, and brings these rules along.
struct Brings(Said, Caller);

impl Ask for Brings {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0
    }

    fn newest(&self) -> Option<Caller> {
        Some(self.1.clone())
    }
}

/// The same rules, with one "never" more.
fn but_never(caller: &Caller, what: Option<What>, place: Where) -> Caller {
    let mut newer = caller.clone();
    newer.layers[0].rules.push(Rule { answer: Answer::Never, ..allows("no", what, place) });
    newer
}

/// A website that is closed while the question is open isn't shown to the agent any more, also when they said no.
#[test]
fn a_no_brings_the_newest_rules_too() {
    const SHOP: &str = "https://example.com/";
    let widgets = vec![
        w(Role::Window, "Shop"),
        w(Role::Page, "Shop").at(SHOP),
        w(Role::Text, "").at(SHOP).holds("Your balance is 12"),
        w(Role::Button, "Delete").at(SHOP),
    ];
    let mut app = FakeApp::new(1, "App", widgets);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    let shop = || Where::Site(Place::page(SHOP, None).sites()[0].clone());
    desk.caller = common::here();
    desk.caller.kept.push(allows("shop", None, shop()));
    for (newer, shown) in [(desk.caller.clone(), true), (but_never(&desk.caller, None, shop()), false)] {
        let person = Brings(Said::No, newer);
        let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
        let out = desk.engine.act(&call, "App", &json!([{"do": "click", "target": "Delete"}]));
        assert!(out.failed && desk.record().is_empty(), "{}", out.text);
        assert_eq!(out.text.contains("Your balance is 12"), shown, "{}", out.text);
    }
}

/// Their yes to a file doesn't pass a "never" that came with it, and the agent hears that it was a rule.
#[test]
fn a_never_that_comes_while_a_file_is_opened_holds() {
    let desk = Desk::new(vec![apps::form(1)]);
    for (what, opens) in [(What::Pay, true), (What::Install, false)] {
        let person = Brings(Said::Once, but_never(&desk.caller, Some(what), Where::AnyApp));
        let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
        let out = desk.engine.look(&call, Some("Form"), Some("/tmp/Tool.dmg"), None);
        assert_eq!(!out.used.contains_key("no"), opens, "{:?} {}", out.used, out.text);
        assert_eq!(!out.text.contains("never"), opens, "{}", out.text);
    }
}
