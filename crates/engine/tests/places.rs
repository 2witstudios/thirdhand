//! A website is part of what is agreed to: another one, whenever it comes, gets nothing.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::time::Duration;

use common::{Desk, confirmed};
use engine::Call;
use engine::guard::{Ask, Question, Said};
use engine::rules::Where;
use hands::fake::{Does, Fake, FakeApp, Mischief, Twist, Widget, w};
use hands::{Kind, Place, Role};

const SHOP: &str = "https://shop.example.com/cart";
const OTHER: &str = "https://shop.example.net/cart";

fn did(what: &str) -> Vec<Does> {
    vec![Does::Record(what.into())]
}

/// A browser with one page, and in it whatever else is given: controls from 3 on.
fn browser(page: &str, mut more: Vec<Widget>) -> Desk {
    let mut all = vec![w(Role::Window, "Shop"), w(Role::Page, "Shop").at(page)];
    all.append(&mut more);
    let mut app = FakeApp::new(1, "App", all);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    // Every website may be used, so that nothing but the step's own place stands in the way.
    desk.caller.layers[0].rules = vec![common::allows("sites", None, Where::AnySite)];
    desk
}

fn asked(desk: &Desk) -> Vec<String> {
    desk.person.asked.lock().unwrap().iter().map(|q| q.what.clone()).collect()
}

/// Says yes, after something has happened to the desktop.
struct Meanwhile<'a>(&'a Fake, &'a str);

impl Ask for Meanwhile<'_> {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.pass(Duration::from_secs(3));
        let mut world = self.0.world();
        let page = Place::page(SHOP, None);
        for widget in world.apps[0].widgets.iter_mut().filter(|w| w.control.place == page) {
            widget.control.place = Place::page(self.1, None);
        }
        Said::Once
    }
}

#[test]
fn a_page_that_leads_elsewhere_as_it_is_used_gets_nothing() {
    for (role, step) in [
        (Role::Button, ("click", "Next", "")),
        (Role::Field, ("type", "Next", "Ada")),
        (Role::Checkbox, ("click", "Next", "")),
    ] {
        for to in [
            OTHER,
            "",
            "about:blank",
            "https://shop.example.com:8443/cart",
            "http://xn--shp-8na.example.com/",
        ] {
            let desk = browser(SHOP, vec![w(role, "Next").at(SHOP).does(did("used"))]);
            desk.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
            desk.fake.world().suffer(1, &Mischief::Act(1, Twist::Lead(to.into())));
            let out = desk.does(&[step]);
            assert!(confirmed(&out) == 0, "{to}: {}", out.text);
            let world = desk.fake.world();
            assert!(world.journal.is_empty() && world.apps[0].record.is_empty(), "{to}: {}", out.text);
        }
    }
}

#[test]
fn a_yes_for_one_site_is_none_for_another() {
    for (to, runs) in [(SHOP, true), ("https://shop.example.com/other", true), (OTHER, false), ("", false)] {
        let desk = browser(SHOP, vec![w(Role::Button, "Place order").at(SHOP).does(did("ordered"))]);
        let person = Meanwhile(&desk.fake, to);
        let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
        let steps = serde_json::json!([{ "do": "click", "target": "Place order" }]);
        let out = desk.engine.act(&call, "App", &steps);
        assert_eq!(desk.record() == ["ordered"], runs, "{to}: {}", out.text);
    }
}

#[test]
fn the_question_names_the_site_and_those_around_it() {
    let pay = || w(Role::Button, "Pay now");
    for (button, on) in [
        (pay().at(SHOP), "“Pay now” on shop.example.com"),
        (
            pay().framed("https://pay.example.net/f", SHOP),
            "“Pay now” on pay.example.net, in shop.example.com",
        ),
        (pay().framed("about:srcdoc", SHOP), "“Pay now” on shop.example.com"),
        (pay().framed("about:blank", SHOP), "“Pay now” on a website that can't be told, in shop.example.com"),
        (pay().framed("", SHOP), "“Pay now” on a website that can't be told, in shop.example.com"),
        // Reads as another, and is told as it is.
        (pay().at("https://ana:shop.example.com@xn--shp-8na.example.com/"), "on xn--shp-8na.example.com"),
        (pay().at("data:text/html,shop.example.com"), "on a website that can't be told"),
        (pay().at("file:///shop.example.com"), "on a page that is no website's"),
    ] {
        let desk = browser(SHOP, vec![button]);
        let _ = desk.does(&[("click", "Pay now", "")]);
        let asked = asked(&desk);
        assert!(asked.len() == 1 && asked[0].contains(on), "{on}: {asked:?}");
    }
    // Nothing of the kind in an app's own window.
    let desk = Desk::new(vec![FakeApp::new(1, "App", vec![w(Role::Window, "Shop"), pay()])]);
    let _ = desk.does(&[("click", "Pay now", "")]);
    assert!(!asked(&desk)[0].contains(" on "), "{:?}", asked(&desk));
    // A browser's is about the page it shows.
    let desk = browser(SHOP, vec![pay()]);
    let _ = desk.does(&[("click", "Pay now", "")]);
    assert!(asked(&desk)[0].contains(" on shop.example.com"), "{:?}", asked(&desk));
}

/// A frame that can't be told, in an empty one that can't be told either. Without the empty one it is called just as that was.
#[test]
fn a_frame_in_an_empty_frame_is_told_and_used() {
    let empty = Place::page("about:blank", Some(&Place::page(SHOP, None)));
    let inner = Place::page("about:blank", Some(&empty));
    let at = |mut widget: Widget, place: &Place| {
        widget.control.place = place.clone();
        widget
    };
    let pay = at(w(Role::Button, "Pay now").does(did("paid")), &inner);
    let desk = browser(SHOP, vec![at(w(Role::Page, ""), &empty), at(w(Role::Page, ""), &inner), pay]);
    desk.person.yes.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(desk.look("App").contains("Pay now"), "{}", desk.look("App"));
    let out = desk.does(&[("click", "Pay now", "")]);
    let asked = asked(&desk);
    let on = "“Pay now” on a website that can't be told, in shop.example.com";
    assert!(asked.len() == 1 && asked[0].contains(on), "{asked:?} {}", out.text);
    assert_eq!(desk.record(), ["paid"], "{}", out.text);
}

#[test]
fn keys_and_the_menu_go_to_the_page_that_has_the_cursor() {
    let mail = "https://mail.example.org/";
    let desk = browser(SHOP, vec![w(Role::Field, "Message").framed(mail, SHOP).holds("Hello")]);
    {
        let mut world = desk.fake.world();
        let id = world.apps[0].id(3);
        world.apps[0].focus = Some(id);
    }
    let _ = desk.does(&[("press", "return", "")]);
    let asked = asked(&desk);
    assert!(asked.len() == 1 && asked[0].contains(" on mail.example.org, in shop.example.com"), "{asked:?}");
}

#[test]
fn an_agent_sees_whose_a_page_is_and_never_its_address() {
    let page = "https://ana:hunter2@shop.example.com/cart?token=hunter2";
    let desk =
        browser(page, vec![w(Role::Page, "Card").framed("https://pay.example.net/f?key=hunter2", page)]);
    let seen = desk.look("App");
    assert!(seen.contains("page \"Shop\" on shop.example.com\n"), "{seen}");
    assert!(seen.contains("page \"Card\" on pay.example.net\n"), "{seen}");
    assert!(!seen.contains("hunter2"), "{seen}");
}

#[test]
fn a_ref_means_nothing_on_another_site() {
    let away = w(Role::Button, "Next page").does(vec![Does::Lead(4, OTHER.into())]);
    let desk = browser(SHOP, vec![away, w(Role::Button, "Next").at(SHOP).does(did("used"))]);
    let seen = desk.look("App");
    let next = seen.lines().find(|l| l.contains("\"Next\"")).unwrap();
    let next = next.trim().trim_start_matches('[').split(']').next().unwrap().to_owned();
    let out = desk.does(&[("click", "Next page", ""), ("click", next.as_str(), "")]);
    assert!(desk.record().is_empty() && out.text.contains("It isn't in the window now."), "{}", out.text);
}

#[test]
fn what_is_remembered_is_for_one_site() {
    let habit = |button: Widget| {
        let desk = browser(SHOP, vec![button]);
        let _ = desk.does(&[("click", "Zorp", "")]);
        desk.person.asked.lock().unwrap()[0].always.clone()
    };
    let zorp = || w(Role::Button, "Zorp");
    let first = habit(zorp().at(SHOP)).unwrap();
    assert_eq!(habit(zorp().at("https://shop.example.com/other")).unwrap(), first);
    for other in [zorp().at(OTHER), zorp().framed(OTHER, SHOP), zorp()] {
        assert_ne!(habit(other), Some(first.clone()));
    }
    // It could be anyone's.
    for unknown in [zorp().at(""), zorp().framed("data:,", SHOP), zorp().at("file:///a.html")] {
        assert_eq!(habit(unknown), None);
    }
}
