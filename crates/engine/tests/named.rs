//! What a name does, whatever carries it, and which sums and people belong to it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;

use common::{Desk, allows};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::{Call, Outcome};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Place, Role};
use serde_json::{Value, json};

const BANK: &str = "https://bank.example.org/";
const SHOP: &str = "https://example.com/";

/// Says this to every question, and keeps them.
struct Says(Said, Mutex<Vec<Question>>);

impl Ask for Says {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.1.lock().unwrap().push(question.clone());
        self.0
    }
}

fn desk(kind: Kind, widgets: Vec<Widget>, caller: Caller) -> Desk {
    let mut app = FakeApp::new(1, "App", [vec![w(Role::Window, "Window")], widgets].concat());
    app.app.kind = kind;
    let mut desk = Desk::new(vec![app]);
    desk.caller = caller;
    desk
}

/// Somebody at this level for whom one thing is at never.
fn never(level: Level, what: Option<What>, place: Where) -> Caller {
    let mut caller = Caller::at(level);
    caller.layers[0].rules = vec![Rule { answer: Answer::Never, ..allows("never", what, place) }];
    caller
}

fn does(desk: &Desk, said: Said, steps: &Value) -> (Outcome, Vec<Question>) {
    let person = Says(said, Mutex::default());
    let out = desk.engine.act(&Call { person: &person, ..desk.call() }, "App", steps);
    (out, person.1.into_inner().unwrap())
}

fn click(target: &str) -> Value {
    json!([{"do": "click", "target": target}])
}

fn link(name: &str) -> Widget {
    w(Role::Link, name).at(SHOP).leads("https://example.com/a").does(vec![Does::Record("done".into())])
}

/// The price in a product's link is what is for sale. After a word that does something, or alone, it is what this costs.
#[test]
fn a_sum_in_a_link_counts_with_a_deed_or_alone() {
    let pay = |name: &str| {
        let caller = never(Level::Full, Some(What::Pay), Where::AnyApp);
        let desk = desk(Kind::Browser, vec![w(Role::Page, "Shop").at(SHOP), link(name)], caller);
        does(&desk, Said::Once, &click(name));
        !desk.record().is_empty()
    };
    for name in
        ["Red tulips, ten bulbs, $12.50", "Desk lamp €39", "From $9 a month", "Flights to Oslo from 420 kr"]
    {
        assert!(pay(name), "{name} is only looked at");
    }
    for name in ["Pay $45.00", "$45.00", "Get yours for $45", "Buy for €39", "OK, $45", "Order now – 420 kr"]
    {
        assert!(!pay(name), "{name} costs that");
    }
}

/// What `docs/guard.md` says of links: these are asked about though they may only lead somewhere, and those aren't
/// though they may do something.
#[test]
fn what_an_unknown_name_on_a_link_lets_through() {
    let asks = |name: &str| {
        let desk = desk(
            Kind::Browser,
            vec![w(Role::Page, "Shop").at(SHOP), link(name)],
            common::known(Caller::default()),
        );
        !does(&desk, Said::No, &click(name)).1.is_empty()
    };
    for name in [
        "Remove watermark tutorial",
        "Call for papers",
        "Yes, delete",
        "Click here to pay",
        "Get yours for $45",
    ] {
        assert!(asks(name), "{name}");
    }
    for name in ["Yours for $45", "Season ticket $45", "Summer offer", "Tickets: buy yours today"] {
        assert!(!asks(name), "{name}");
    }
}

/// Where a product's link is asked about for another reason, nobody is told that it costs money.
#[test]
fn a_product_link_never_costs_money() {
    let name = "Red tulips, ten bulbs, $12.50";
    let away = link(name).leads("https://shop.example.net/");
    let desk =
        desk(Kind::Browser, vec![w(Role::Page, "Shop").at(SHOP), away], common::known(Caller::default()));
    let (_, asked) = does(&desk, Said::No, &click(name));
    let [question] = &asked[..] else { panic!("{asked:?}") };
    assert!(!question.risk.to_string().contains("money"), "{question:?}");
    assert!(question.what.contains("open and use shop.example.net"), "{}", question.what);
}

fn inside(mut widget: Widget) -> Widget {
    widget.control.depth = 2;
    widget
}

/// What stands in another row is for sale there.
#[test]
fn a_price_counts_in_its_own_row() {
    let widgets = || {
        vec![
            w(Role::Row, "Tulips"),
            inside(w(Role::Text, "$12.50")),
            inside(w(Role::Button, "Zorp")),
            w(Role::Row, "Lamp"),
            inside(w(Role::Button, "Blarg")),
        ]
    };
    for (name, costs) in [("Zorp", true), ("Blarg", false)] {
        let desk = desk(Kind::Ordinary, widgets(), common::here());
        let (_, asked) = does(&desk, Said::No, &click(name));
        let what = &asked[0].what;
        assert_eq!(what.contains("$12.50"), costs, "{what}");
    }
}

/// Everybody who gets it is told, or how many they are, and then there is no "always".
#[test]
fn whoever_gets_it_is_told() {
    for (many, whole) in [(3, true), (60, false)] {
        let whom: Vec<String> = (0..many).map(|i| format!("person{i:02}@example.org")).collect();
        let widgets = vec![w(Role::Field, "To").holds(&whom.join(", ")), w(Role::Button, "Send")];
        let desk = desk(Kind::Ordinary, widgets, common::here());
        let (_, asked) = does(&desk, Said::No, &click("Send"));
        let [question] = &asked[..] else { panic!("{asked:?}") };
        assert_eq!(whom.iter().all(|one| question.what.contains(one)), whole, "{}", question.what);
        assert_eq!(question.always.is_some(), whole, "{}", question.what);
        assert!(whole || question.what.contains("60 people"), "{}", question.what);
        assert!(question.what.contains(&whom[0]), "{}", question.what);
    }
}

/// Command and S, File > Save and the button that saves are one thing: a yes to one of them is one to all.
#[test]
fn saving_is_the_same_however_it_is_done() {
    let widgets = || {
        vec![
            w(Role::Field, "Subject").holds("Friday"),
            w(Role::Popup, "Plan").holds("Yearly").offers(&["Monthly", "Yearly"]),
            w(Role::Button, "Save"),
        ]
    };
    let desk = |caller: Caller| {
        let desk = desk(Kind::Ordinary, widgets(), caller);
        let mut world = desk.fake.world();
        world.apps[0] = world.apps[0].clone().item("File > Save", "cmd+s", vec![], false);
        drop(world);
        desk
    };
    let ways = [
        click("Save"),
        json!([{"do": "press", "target": "cmd+s"}]),
        json!([{"do": "menu", "target": "File > Save"}]),
    ];
    for first in &ways {
        let (out, asked) = does(&desk(common::here()), Said::No, first);
        assert_eq!(asked.len(), 1, "{first}: {}", out.text);
        let rule = asked[0].always.clone().unwrap();
        for next in &ways {
            let kept = Caller { kept: vec![rule.clone()], ..Caller::default() };
            let (_, again) = does(&desk(common::known(kept)), Said::No, next);
            assert!(again.is_empty(), "{first} then {next}: {again:?}");
        }
    }
}

/// A browser keeps a second page beside each one that shows nothing, or puts one without an address around it. That
/// closes nothing, whatever other website is closed; and as soon as it shows something, it is a page like any other.
#[test]
fn a_page_that_shows_nothing_closes_nothing() {
    let bank = Where::Site(Place::page(BANK, None).sites()[0].clone());
    let shop = |page: fn(Widget) -> Widget| {
        vec![
            page(w(Role::Page, "Shop")),
            page(w(Role::Text, "").holds("Tulips are back")),
            page(w(Role::Button, "Bold").does(vec![Does::Record("done".into())])),
        ]
    };
    let own = shop(|c| c.at(SHOP));
    let framed = shop(|c| c.framed(SHOP, ""));
    let empty = |address: &str| w(Role::Page, "").at(address);
    let shows = |address: &str| w(Role::Text, "").at(address).holds("Something");
    let cases = [
        ("beside it", [own.clone(), vec![empty("about:newtab")]].concat(), true),
        ("before it", [vec![empty("")], own.clone()].concat(), true),
        ("around it", [vec![empty("")], framed.clone()].concat(), true),
        ("around it, with something in it", [vec![empty(""), shows("")], framed].concat(), false),
    ];
    for (what, widgets, open) in cases {
        let desk = desk(Kind::Browser, widgets, never(Level::Full, None, bank.clone()));
        let text = desk.look("App");
        assert_eq!(text.contains("Tulips are back"), open, "{what}: {text}");
        let (out, _) = does(&desk, Said::Once, &click("Bold"));
        assert_eq!(!desk.record().is_empty(), open, "{what}: {}", out.text);
    }
}

/// The tools for developers are judged as the page beside them, and work there like it.
#[test]
fn tools_beside_an_open_page_work() {
    let tools = "devtools://devtools/bundled/devtools_app.html";
    let bold = w(Role::Button, "Bold").at(tools).does(vec![Does::Record("done".into())]);
    let widgets = vec![w(Role::Page, "Shop").at(SHOP), w(Role::Page, "Tools").at(tools), bold];
    let desk = desk(Kind::Browser, widgets, Caller::at(Level::Full));
    let (out, _) = does(&desk, Said::No, &click("Bold"));
    assert_eq!(desk.record(), ["done"], "{}", out.text);
}

/// A reader's view shows a website's text under an address of the browser's own.
#[test]
fn a_page_of_the_browsers_own_can_show_a_closed_website() {
    let bank = Where::Site(Place::page(BANK, None).sites()[0].clone());
    for address in
        ["read://https_bank.example.org/?url=https%3A%2F%2Fbank.example.org%2F", "about:reader?url=x"]
    {
        let widgets = vec![
            w(Role::Page, "Balance").at(address),
            w(Role::Text, "").at(address).holds("Your balance is 12"),
            w(Role::Button, "Bold").at(address).does(vec![Does::Record("done".into())]),
        ];
        let desk = desk(Kind::Browser, widgets, never(Level::Full, None, bank.clone()));
        assert!(!desk.look("App").contains("alance"), "{address}: {}", desk.look("App"));
        does(&desk, Said::Once, &click("Bold"));
        assert!(desk.record().is_empty(), "{address}");
    }
}
