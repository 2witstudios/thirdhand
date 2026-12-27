//! A browser that shows no page: while one loads, and while a page's `prompt()` is open. Which website that is isn't
//! known then, so it can be one that was ruled out, and never that of another window. What the windows look like is what
//! #112 recorded of four browsers.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::{Desk, allows};
use engine::Outcome;
use engine::guard::{Guard, Verdict};
use engine::risk::Risk;
use engine::rules::{Answer, Caller, Level, Rule, Where};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Action, Hands, Id, Kind, Moment, Role, Scope, Site};

const SHOP: &str = "https://shop.example/";
const ASKS: &str = "What is the code on the back?";
const UNTOLD: &str = "a website that can't be told";
type Step = (&'static str, &'static str, &'static str);

fn does(mut widget: Widget, depth: u8) -> Widget {
    widget.control.depth = depth;
    if widget.control.role == Role::Button { widget.does(vec![Does::Record("done".into())]) } else { widget }
}

/// The browser's own buttons and its field for addresses.
fn bar(address: &str) -> Vec<Widget> {
    let mut all = vec![w(Role::Window, "Shop"), w(Role::Field, "Address and search bar").holds(address)];
    all.extend(
        ["Back", "Reload this page", "New Tab", "Share", "Downloads"]
            .map(|name| does(w(Role::Button, name), 1)),
    );
    all
}

/// A question of a page's, as the browser puts it into a group of its own. One has its text in a field beside the one to
/// fill in, which has no name, and the others make it that field's name.
fn prompt(says: &str, named: bool) -> Vec<Widget> {
    let mut text = w(Role::Area, "").holds(says);
    let mut all = vec![does(w(Role::Group, if named { "bank.example says" } else { "" }), 1)];
    if !named {
        text.control.depth = 2;
        all.push(text);
    }
    all.push(does(w(Role::Field, if named { says } else { "" }), 2));
    all.extend(["Cancel", "OK"].map(|name| does(w(Role::Button, name), 2)));
    all
}

/// The same in a small window of its own, with nothing around the field and its buttons.
fn window(says: &str) -> Vec<Widget> {
    let mut all = prompt(says, true);
    all[0] = w(Role::Window, "bank.example says");
    all
}

fn page() -> Widget {
    w(Role::Page, "Shop").at(SHOP)
}

fn rule(answer: Answer, host: &str) -> Rule {
    Rule { answer, ..allows("host", None, Where::Site(Site::Host(host.into()))) }
}

/// One who may be in every app and in the shop, and never at the bank. At Full, or asked about the rest.
fn desk(level: Level, all: Vec<Widget>) -> Desk {
    let mut app = FakeApp::new(1, "App", all);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = Caller::at(level);
    desk.caller.layers[0].rules =
        vec![rule(Answer::Never, "bank.example"), rule(Answer::Allow, "shop.example")];
    desk.caller.layers[0].rules.push(allows("app", None, Where::AnyApp));
    desk
}

/// With the cursor in the field of the page's question, or else in the one for addresses.
fn at_field(desk: Desk) -> Desk {
    let fields = |w: &&Widget| w.control.role == Role::Field;
    let id = desk.fake.world().apps[0]
        .widgets
        .iter()
        .filter(fields)
        .max_by_key(|w| w.control.depth)
        .map(|w| w.control.id);
    desk.fake.world().apps[0].focus = id;
    desk
}

/// Whether nothing was done, and nobody could have said yes to it.
fn stopped(desk: &Desk, out: &Outcome) -> bool {
    desk.person.yes.store(true, Ordering::SeqCst);
    out.failed && desk.record().is_empty() && desk.fake.world().journal.is_empty()
}

const CLICKS: Step = ("click", "OK", "");
const SHARES: Step = ("click", "Share", "");
const RETURN: Step = ("press", "return", "");

#[test]
fn a_never_holds_where_no_page_is_to_be_seen() {
    for named in [false, true] {
        for step in [CLICKS, RETURN, SHARES] {
            let desk = at_field(desk(Level::Full, [bar("bank.example"), prompt(ASKS, named)].concat()));
            let out = desk.does(&[step]);
            assert!(stopped(&desk, &out), "{named} {step:?}: {}", out.text);
        }
    }
}

/// The shop's window is open beside it, and the shop is allowed.
#[test]
fn another_windows_page_says_nothing_of_it() {
    let shop = || [bar("shop.example"), vec![page()]].concat();
    for all in [[shop(), window(ASKS)].concat(), [window(ASKS), shop()].concat()] {
        for step in [CLICKS, RETURN] {
            let full = at_field(desk(Level::Full, all.clone()));
            let out = full.does(&[step]);
            assert!(stopped(&full, &out), "{step:?}: {}", out.text);
            // Nor what isn't known to be in either: a key with the cursor nowhere.
            let nowhere = desk(Level::Full, all.clone());
            let out = nowhere.does(&[RETURN]);
            assert!(stopped(&nowhere, &out), "{}", out.text);
        }
        let asks = desk(Level::Ask, all).without_never();
        asks.does(&[CLICKS]);
        assert!(asks.asked().iter().any(|q| q.contains(UNTOLD)), "{:?}", asks.asked());
    }
}

trait Asked {
    fn without_never(self) -> Desk;
    fn asked(&self) -> Vec<String>;
}

impl Asked for Desk {
    fn without_never(mut self) -> Desk {
        self.caller.layers[0].rules.remove(0);
        self
    }
    fn asked(&self) -> Vec<String> {
        self.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect()
    }
}

#[test]
fn a_page_that_comes_is_waited_for_and_one_that_never_does_is_asked_about() {
    for (ms, loads, comes) in [
        (300, false, true),
        (300, true, true),
        (2_000, true, true),
        (2_000, false, false),
        (60_000, true, false),
    ] {
        let mut late = page();
        late.hidden = true;
        let desk = desk(Level::Ask, [bar("shop.example"), vec![late]].concat()).without_never();
        desk.fake.world().by_itself(1, Duration::from_millis(ms), Does::Show(8, true));
        if loads {
            desk.fake.world().by_itself(1, Duration::ZERO, Does::Load(ms));
        }
        desk.person.yes.store(true, Ordering::SeqCst);
        let out = desk.does(&[("click", "Downloads", "")]);
        let told = desk.asked().iter().any(|q| q.contains(UNTOLD));
        assert_eq!((told, desk.record().len()), (!comes, 1), "{ms} {loads}: {}", out.text);
    }
}

/// Or nobody could begin in an empty browser.
#[test]
fn what_goes_to_no_page_stays_free() {
    let empty = || desk(Level::Full, bar(SHOP));
    for step in [
        ("click", "Back", ""),
        ("click", "New Tab", ""),
        ("click", "Reload this page", ""),
        ("press", "cmd+t", ""),
        ("press", "cmd+r", ""),
        ("press", "cmd+l", ""),
        ("type", "Address and search bar", SHOP),
        RETURN,
    ] {
        let desk = at_field(empty());
        let out = desk.does(&[step]);
        assert!(!desk.fake.world().journal.is_empty(), "{step:?}: {}", out.text);
        assert!(desk.asked().is_empty(), "{step:?}");
        let done = desk.fake.world().journal[0].at.0;
        assert!(done < Duration::from_millis(500), "{step:?} waits for no page: {done:?}");
    }
}

/// A page can ask for one there too, and the browser's field for it may have no name.
#[test]
fn no_password_is_typed_where_a_page_asks_for_one() {
    for (says, secret) in
        [("Your password, please", true), ("Bitte das Passwort eingeben", true), (ASKS, false)]
    {
        for named in [false, true] {
            for beside in [false, true] {
                let page = if beside { vec![page()] } else { Vec::new() };
                let all = [bar("shop.example"), prompt(says, named), page].concat();
                let desk = at_field(desk(Level::Ask, all).without_never());
                desk.person.yes.store(true, Ordering::SeqCst);
                let out = desk.does(&[("press", "x", "")]);
                let told = out.text.contains("doesn't type passwords");
                assert_eq!(told, secret, "{says} {named} {beside}: {}", out.text);
            }
        }
    }
}

/// It answers the page, and goes to no address, whatever the page calls the field.
#[test]
fn return_in_a_pages_question_sends_the_answer() {
    for says in [ASKS, "Address and search bar", "Search or enter address", "Find in page", "Search"] {
        for named in [false, true] {
            let all = [bar("shop.example"), prompt(says, named), vec![page()]].concat();
            let desk = at_field(desk(Level::Ask, all));
            let id = desk.fake.world().apps[0].focus.unwrap();
            assert_ne!(id, Id(1002), "not the browser's own");
            desk.does(&[RETURN]);
            let asked = desk.asked();
            assert!(asked.len() == 1 && !asked[0].contains("search the web"), "{says} {named}: {asked:?}");
            assert!(desk.person.asked.lock().unwrap()[0].risk == Risk::Send, "{says} {named}: {asked:?}");
        }
    }
}

/// Another field that the browser has beside a page is what it is called: nothing there says no.
#[test]
fn a_field_beside_done_is_no_question() {
    let find = [w(Role::Group, ""), w(Role::Field, "Find in page"), does(w(Role::Button, "Done"), 2)];
    let find = find.into_iter().enumerate().map(|(i, w)| does(w, 1 + u8::from(i > 0))).collect();
    let desk = at_field(desk(Level::Ask, [bar("shop.example"), find, vec![page()]].concat()));
    let out = desk.does(&[RETURN]);
    assert!(
        desk.asked().is_empty() && !desk.fake.world().journal.is_empty(),
        "{:?} {}",
        desk.asked(),
        out.text
    );
}

/// Judged by itself, since the agent isn't told of such a field while any website is closed.
#[test]
fn what_is_typed_into_a_pages_question_is_for_a_website_that_cannot_be_told() {
    let desk = desk(Level::Ask, [bar("bank.example"), prompt(ASKS, true)].concat());
    let app = desk.fake.world().apps[0].app.clone();
    let view = desk.fake.read(&app, Scope::Whole, Moment(Duration::from_secs(1))).unwrap();
    let judge = |name: &str| {
        let field = view.controls.iter().find(|c| c.label == name && c.role == Role::Field).unwrap();
        let action = Action::Write(field.clone(), "123".into());
        Guard::default().judge(
            &common::table(&common::here()),
            common::case(app.clone(), action, &view),
            None,
        )
    };
    assert!(matches!(judge(ASKS), Verdict::Ask(q) if q.what.contains(UNTOLD)));
}

/// The field for addresses stays one beside such a question.
#[test]
fn an_address_beside_a_question_is_one() {
    let more = (0..40).map(|n| w(Role::Text, &format!("Bookmark {n}"))).collect();
    let desk = desk(Level::Ask, [bar("other.example"), more, prompt(ASKS, false), vec![page()]].concat());
    desk.fake.world().apps[0].focus = Some(Id(1002));
    desk.does(&[RETURN]);
    assert!(desk.asked()[0].contains("open and use other.example"), "{:?}", desk.asked());
}
