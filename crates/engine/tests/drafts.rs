//! One draft says what goes along with a step: the question tells it, a change of it is asked about again, and the
//! receipt repeats it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "drafts/whole.rs"]
mod whole;

use std::sync::Mutex;
use std::time::Duration;

use common::{Desk, ONCE_MORE};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{Call, Outcome};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role};
use serde_json::{Value, json};

/// Says yes to everything, and does this to the window before each answer, as long as there is something.
struct Yes<'a>(&'a Desk, Mutex<Vec<Does>>, Mutex<Vec<String>>);

impl Ask for Yes<'_> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        self.2.lock().unwrap().push(question.what.clone());
        if let Some(change) = self.1.lock().unwrap().pop() {
            self.0.fake.world().by_itself(1, Duration::ZERO, change);
            self.0.fake.pass(Duration::from_millis(10));
        }
        Said::Once
    }
}

/// A message to Ana, with a file and what it costs.
fn message() -> Desk {
    let mut secret = w(Role::Field, "Password for the file");
    secret.control.secure = true;
    let widgets = vec![
        w(Role::Window, "New message"),
        w(Role::Field, "To").holds("ana@example.org"),
        w(Role::Area, "Message").holds("The plan is ready."),
        w(Role::Button, "plan.pdf"),
        w(Role::Checkbox, "Ask for a receipt"),
        w(Role::Text, "Postage: $2.50"),
        secret,
        w(Role::Button, "Send").does(vec![Does::Record("sent to {2}".into())]),
    ];
    desk(widgets)
}

fn desk(widgets: Vec<Widget>) -> Desk {
    Desk::new(vec![FakeApp::new(1, "Post", widgets)])
}

/// What came of the steps, and what was asked.
fn act(desk: &Desk, changes: Vec<Does>, steps: &Value) -> (Outcome, Vec<String>) {
    let person = Yes(desk, Mutex::new(changes), Mutex::default());
    let call = Call { person: &person, ..desk.call() };
    let out = desk.engine.act(&call, "Post", steps);
    (out, person.2.into_inner().unwrap())
}

fn send() -> Value {
    json!([{"do": "click", "target": "Send"}])
}

#[track_caller]
fn has(text: &str, all: &[&str]) {
    let missing: Vec<_> = all.iter().filter(|t| !text.contains(**t)).collect();
    assert!(missing.is_empty(), "no {missing:?} in:\n{text}");
}

const GOES: [&str; 6] = [
    "to ana@example.org",
    "“Message”: “The plan is ready.”",
    "“plan.pdf”",
    "“Ask for a receipt” off",
    "$2.50",
    "Couldn't be read: “Password for the file”",
];

#[test]
fn the_question_and_the_receipt_say_the_same() {
    let desk = message();
    let (out, asked) = act(&desk, vec![], &send());
    assert_eq!(asked.len(), 1);
    has(&asked[0], &GOES);
    let line = out.text.lines().find(|l| l.contains("step 1: what may have gone along: ")).unwrap();
    has(line, &GOES);
    assert_eq!(desk.record(), ["sent to ana@example.org"]);
    // Nobody has to be asked for it to be told.
    let mut desk = message();
    desk.caller = Caller::at(Level::Full);
    // A sum beside it has to be allowed as well, and is.
    let (out, asked) = act(&desk, vec![], &send());
    assert!(asked.is_empty(), "{asked:?}");
    has(&out.text, &GOES);
}

/// Whoever says yes to the second question gets what that one says.
#[test]
fn what_changed_is_asked_about_again() {
    let desk = message();
    let other = Does::Say(2, "everyone@example.org".into());
    let (out, asked) = act(&desk, vec![other], &send());
    assert_eq!(asked.len(), 2, "{}", out.text);
    assert!(!asked[0].starts_with(ONCE_MORE) && asked[1].starts_with(ONCE_MORE));
    has(&asked[1], &["to everyone@example.org"]);
    has(&out.text, &["what may have gone along: for $2.50 (“Postage”), to everyone@example.org"]);
    assert_eq!(desk.record(), ["sent to everyone@example.org"]);
}

/// Nobody is asked for ever.
#[test]
fn what_keeps_changing_is_not_done() {
    let desk = message();
    let changes = ["a", "b", "c", "d"].map(|name| Does::Say(2, format!("{name}@example.org")));
    let (out, asked) = act(&desk, changes.to_vec(), &send());
    assert_eq!(asked.len(), 2);
    has(&out.text, &["so their yes was for something else"]);
    assert!(out.failed && desk.record().is_empty());
}

/// What this call filled in, and the window no longer shows, may go along too.
#[test]
fn what_was_filled_in_and_is_out_of_sight_is_said_to_be() {
    let widgets = vec![
        w(Role::Window, "New message"),
        w(Role::Tab, "Details").does(vec![Does::Show(3, false)]),
        w(Role::Field, "Reference"),
        w(Role::Button, "Send").does(vec![Does::Record("sent".into())]),
    ];
    let steps = json!([
        {"do": "type", "target": "Reference", "text": "Invoice 7"},
        {"do": "click", "target": "Details"},
        {"do": "click", "target": "Send"},
    ]);
    let desk = desk(widgets);
    let (out, asked) = act(&desk, vec![], &steps);
    assert_eq!(asked.len(), 1, "{}", out.text);
    let gone = "Filled in before and out of sight now: “Reference”: “Invoice 7”";
    has(&asked[0], &[gone]);
    has(&out.text, &[gone]);
}

/// What the agent may not hear of a page it doesn't hear from the receipt.
#[test]
fn a_receipt_does_not_tell_of_a_closed_page() {
    let widgets = vec![
        w(Role::Window, "Shop"),
        w(Role::Page, "Shop").at("https://example.com/"),
        w(Role::Field, "To").holds("ana@example.org").at("https://example.com/"),
        w(Role::Button, "Send").at("https://example.com/"),
        w(Role::Page, "Bank").at("https://bank.example.org/"),
        w(Role::Text, "").holds("Your secret balance is 12").at("https://bank.example.org/"),
    ];
    let desk = desk(widgets);
    desk.fake.world().apps[0].app.kind = Kind::Browser;
    let (out, _) = act(&desk, vec![], &send());
    assert!(!out.text.contains("secret"), "{}", out.text);
    has(&out.text, &["what may have gone along: more than you may see"]);
}

/// Generated windows, in which one thing changes while the person thinks. What they said yes to last is what goes, and
/// the receipt says the same. What there is, is read here from the window itself.
#[test]
fn whatever_changes_is_never_sent_unseen() {
    let (mut twice, mut n) = (0, 7_u64);
    let mut roll = |most: u64| {
        n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (n >> 33) % most
    };
    for _ in 0..1_000 {
        let thing = |i: usize, kind: u64, x: u64| match kind {
            0 => w(Role::Field, &format!("Field {i}")).holds(&format!("text {x}")),
            1 => w(Role::Popup, &format!("Choice {i}"))
                .offers(&["One", "Two"])
                .holds(["One", "Two"][x as usize % 2]),
            2 => w(Role::Text, "").holds(&format!("Total {i}: ${x}.00")),
            3 => w(Role::Button, &format!("person{x}@example.org")),
            4 => w(Role::Button, &format!("scan {i} {x}.pdf")),
            _ => {
                let mut row = w(Role::Row, &format!("Guest {i} {x}"));
                row.control.selected = true;
                row
            }
        };
        let things: Vec<(u64, u64)> = (0..1 + roll(8)).map(|_| (roll(6), roll(50))).collect();
        let mut widgets = vec![w(Role::Window, "Order")];
        widgets.extend(things.iter().enumerate().map(|(i, (kind, x))| thing(i, *kind, *x)));
        widgets.push(w(Role::Button, "Send").does(vec![Does::Record("sent".into())]));
        let (at, x) = (roll(things.len() as u64) as usize, roll(50));
        let new = thing(at, things[at].0, x).control;
        let id = at as u64 + 2;
        let change = if new.role.writes() || matches!(new.role, Role::Popup | Role::Text) {
            Does::Say(id, new.value)
        } else {
            Does::Rename(id, new.label)
        };
        let desk = desk(widgets);
        let (out, asked) = act(&desk, vec![change], &send());
        assert_eq!(desk.record(), ["sent"], "{}", out.text);
        let there: Vec<String> = {
            let world = desk.fake.world();
            let all = world.apps[0].widgets.iter().map(|w| &w.control);
            let all = all.filter(|c| !matches!(c.role, Role::Window) && c.label != "Send");
            all.map(|c| if c.value.is_empty() { c.label.clone() } else { c.value.clone() }).collect()
        };
        let there: Vec<&str> = there.iter().map(|t| t.split(": ").last().unwrap()).collect();
        has(asked.last().unwrap(), &there);
        has(&out.text, &there);
        twice += usize::from(asked.len() == 2);
    }
    // One roll in fifty comes to the same thing.
    assert!((700..1_000).contains(&twice), "{twice}");
}

/// Whoever reads only the first words knows what is bought, and that nobody is named who gets it.
#[test]
fn the_first_words_say_what_is_bought_and_whom_it_goes_to() {
    let shop = |button: &str| {
        desk(vec![
            w(Role::Window, "Shop"),
            w(Role::Heading, "White roses"),
            w(Role::Text, "$9.00"),
            w(Role::Heading, "Red tulips"),
            w(Role::Text, "$12.50"),
            w(Role::Button, button),
        ])
    };
    for button in ["Add to cart", "Buy now", "Place order"] {
        let steps = json!([{"do": "click", "target": button}]);
        let (_, asked) = act(&shop(button), vec![], &steps);
        let begins = format!("click “{button}”, under “Red tulips”");
        assert!(asked[0].starts_with(&begins), "{asked:?}");
        let (at, says) = (asked[0].find("$12.50"), asked[0].find(". "));
        assert!(at.is_some() && says.is_none_or(|says| at < Some(says)), "{asked:?}");
    }
    // A sum is no name for what is bought.
    let dear = desk(vec![w(Role::Window, "Shop"), w(Role::Heading, "$45.00"), w(Role::Button, "Buy now")]);
    let (_, asked) = act(&dear, vec![], &json!([{"do": "click", "target": "Buy now"}]));
    assert!(asked[0].starts_with("click “Buy now”, for $45.00"), "{asked:?}");
    let alone = desk(vec![w(Role::Window, "Post"), w(Role::Button, "Send")]);
    let (_, asked) = act(&alone, vec![], &send());
    assert!(asked[0].starts_with("click “Send”, and it isn't shown to whom"), "{asked:?}");
}

/// What the person wrote comes before what only stands there, and a file is called one.
#[test]
fn what_is_written_comes_before_what_only_stands_there() {
    let mut old = w(Role::Row, "Ana Silva, Lunch on Friday");
    old.control.selected = true;
    let mail = desk(vec![
        w(Role::Window, "Mail"),
        old,
        w(Role::Field, "To").holds("ana@example.org"),
        w(Role::Area, "Body").holds("Noon is fine."),
        w(Role::Button, "Menu.pdf"),
        w(Role::Button, "Send"),
    ]);
    let (_, asked) = act(&mail, vec![], &send());
    let all = [
        "click “Send”, to ana@example.org",
        "With “Body”: “Noon is fine.”",
        "Selected: “Ana Silva, Lunch on Friday”",
        "Files shown there, which may go along: “Menu.pdf”",
    ];
    assert_eq!(asked, [all.join(". ")]);
}

/// The heading is that of its own dialog, and a sum is told with what it is for once, however often it stands there.
#[test]
fn each_thing_is_told_with_what_it_belongs_to() {
    let inside = |w: Widget| w.at("https://shop.example.com/");
    let widgets = [
        w(Role::Heading, "Your cart"),
        w(Role::Text, "Delivery: $3.00"),
        w(Role::Text, "Total"),
        w(Role::Text, "$15.50"),
        w(Role::Text, "$15.50"),
        w(Role::Button, "Pay now"),
    ];
    let page = [w(Role::Window, "Shop"), inside(w(Role::Page, "Shop"))];
    let shop = desk(page.into_iter().chain(widgets.map(inside)).collect());
    shop.fake.world().apps[0].app.kind = Kind::Browser;
    let (_, asked) = act(&shop, vec![], &json!([{"do": "click", "target": "Pay now"}]));
    has(asked.last().unwrap(), &["under “Your cart”, for $15.50 (“Total”), $3.00 (“Delivery”)"]);
}

/// The browser's own tab is called like the window. One that the page draws can say what goes along, and an app's can too.
#[test]
fn the_tab_of_the_browser_itself_is_not_told() {
    let selected = |name| {
        let mut tab = w(Role::Tab, name);
        tab.control.selected = true;
        tab
    };
    let inside = |w: Widget| w.at("https://shop.example.com/");
    let page = [w(Role::Page, "Shop"), selected("Express"), w(Role::Button, "Send")].map(inside);
    let own = [w(Role::Window, "Shop, all of it - Browser"), selected("Shop, all of it")];
    let shop = desk(own.into_iter().chain(page).collect());
    for (kind, told) in
        [(Kind::Browser, "Selected: “Express”"), (Kind::Ordinary, "Selected: “Shop, all of it”, “Express”")]
    {
        shop.fake.world().apps[0].app.kind = kind;
        let (_, asked) = act(&shop, vec![], &send());
        assert!(asked.last().unwrap().ends_with(told), "{kind:?}: {asked:?}");
    }
}

/// A dialog without a heading isn't under the one of the page behind it. And what was filled in behind it goes out of
/// sight while the person thinks: nothing in the dialog changes, and it is another draft.
#[test]
fn what_is_behind_a_dialog_is_told_as_what_it_is() {
    let inner = |mut c: Widget| {
        c.control.depth = 2;
        c
    };
    let order = desk(vec![
        w(Role::Window, "Shop"),
        w(Role::Heading, "Red tulips"),
        w(Role::Field, "Card text"),
        w(Role::Dialog, "Order"),
        inner(w(Role::Text, "It arrives on Friday")),
        inner(w(Role::Button, "Buy now").does(vec![Does::Record("bought".into())])),
    ]);
    let steps = json!([
        {"do": "type", "target": "Card text", "text": "For Ana"},
        {"do": "click", "target": "Buy now"},
    ]);
    let (out, asked) = act(&order, vec![Does::Show(3, false)], &steps);
    assert_eq!(asked.len(), 2, "{asked:?} {}", out.text);
    assert!(asked.iter().all(|what| !what.contains("Red tulips")), "{asked:?}");
    has(&asked[1], &[ONCE_MORE, "out of sight now: “Card text”: “For Ana”"]);
    assert_eq!(order.record(), ["bought"]);
}

/// What was sent off doesn't go along with the next step too, and where nobody knows what a step does and nobody was
/// asked, nothing is said to have gone along.
#[test]
fn nothing_is_told_where_nothing_goes_along() {
    let widgets = vec![
        w(Role::Window, "New message"),
        w(Role::Area, "Message"),
        w(Role::Button, "Send").does(vec![Does::Record("sent".into()), Does::Show(2, false)]),
        w(Role::Button, "Delete"),
        w(Role::Button, "Frobnicate").does(vec![Does::Record("done".into())]),
    ];
    let steps = json!([
        {"do": "type", "target": "Message", "text": "The plan is ready."},
        {"do": "click", "target": "Send"},
        {"do": "click", "target": "Delete"},
    ]);
    let (out, asked) = act(&desk(widgets.clone()), vec![], &steps);
    assert_eq!(asked.len(), 2, "{}", out.text);
    has(&asked[0], &["The plan is ready."]);
    assert!(!asked[1].contains("The plan is ready."), "{}", asked[1]);
    let mut desk = desk(widgets);
    desk.caller = Caller::at(Level::Full);
    desk.fake.world().apps[0].widgets[1].control.value = "The plan is ready.".into();
    let (out, _) = act(&desk, vec![], &json!([{"do": "click", "target": "Frobnicate"}]));
    assert_eq!(desk.record(), ["done"], "{}", out.text);
    assert!(!out.text.contains("gone along"), "{}", out.text);
}

/// Saving is asked about by whatever a dialog asks, however much else it holds. What does nothing there runs beside any
/// question.
#[test]
fn a_question_is_asked_only_for_what_answers_it() {
    let inner = |mut c: Widget| {
        c.control.depth = 2;
        c
    };
    for (button, asks) in [("Save", 1), ("Copy", 0), ("Help", 0)] {
        for lines in [0, 200] {
            let mut widgets = vec![
                w(Role::Window, "Letter"),
                w(Role::Dialog, "Size"),
                inner(w(Role::Text, "Would you like to keep the new size?")),
                inner(w(Role::Button, button)),
            ];
            widgets.extend((0..lines).map(|n| inner(w(Role::Text, &format!("Line {n}")))));
            let (out, asked) = act(&desk(widgets), vec![], &json!([{"do": "click", "target": button}]));
            assert_eq!(asked.len(), asks, "{button}, {lines}: {asked:?} {}", out.text);
        }
    }
}
