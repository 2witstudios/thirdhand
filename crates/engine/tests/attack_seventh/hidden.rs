//! What a browser says of pages that the agent may not see.

use super::*;

/// None of these say anything of a page that isn't allowed.
#[test]
fn a_browser_tells_nothing_of_a_hidden_page() {
    let find = |text: &str| {
        let mut next = w(Role::Button, "Next match");
        next.control.disabled = text != "overdrawn";
        vec![w(Role::Field, "Find in page").does(did("found")), next, w(Role::Button, "secret bookmark")]
    };
    let hides = || vec![never(None, Some(site("bank.example.org")))];
    let mut heard = Vec::new();
    for text in ["overdrawn", "nothing"] {
        let desk = bank(find(text), hides());
        let look = desk.engine.look(&desk.call(), Some("App"), None, None).text;
        assert!(
            !look.contains("secret") && !look.contains("hunter2") && !look.contains("disabled"),
            "{look}"
        );
        let out = desk.act("App", &json!([{"do": "type", "target": "Find in page", "text": text}]));
        assert!(out.failed && !ran(&desk), "{}", out.text);
        heard.push(out.text.replace(text, "it"));
    }
    assert_eq!(heard[0], heard[1]);
    // Its address isn't copied either, and what has the cursor isn't told.
    let desk = bank(Vec::new(), hides());
    let out = desk.does(&[("click", "Address", ""), ("press", "cmd+c", "")]);
    assert!(out.text.contains("REFUSED: press"), "{}", out.text);
    let mut hears = [w(Role::Field, "PIN").secret(), w(Role::Image, "Screen"), w(Role::Button, "Send")]
        .into_iter()
        .map(|on| {
            let desk = bank(vec![on.at(BANK)], hides());
            cursor(&desk, 5);
            desk.does(&[("press", "a", "")]).text
        });
    let first = hears.next().unwrap();
    assert!(hears.all(|text| text == first), "{first}");
}

#[test]
fn a_page_in_an_app_that_is_no_browser_hides_its_window_too() {
    let mut desk = app(Kind::Ordinary, vec![w(Role::Page, "").at(BANK)], Vec::new());
    desk.fake.world().apps[0].widgets[0].control.label = "secret balance".into();
    desk.caller = Caller::default();
    let out = desk.engine.look(&desk.call(), Some("App"), None, Some("nothing"));
    assert!(out.failed && !out.text.contains("secret"), "{}", out.text);
}

/// At Full as well: a website that is closed is in the history, in the tabs and in the menus.
#[test]
fn a_closed_website_is_not_named_by_the_rest_of_the_browser() {
    let widgets = || {
        let mut row = w(Role::Row, "secret from the history");
        row.control.selected = true;
        vec![
            w(Role::Tab, "secret balance"),
            row,
            w(Role::Page, "Shop").at(SHOP),
            // One that every browser has. Any other could be a bookmark.
            w(Role::Button, "Share"),
        ]
    };
    let desk = app(Kind::Browser, widgets(), vec![never(None, Some(site("bank.example.org")))]);
    {
        let mut world = desk.fake.world();
        let app = world.apps[0].clone();
        world.apps[0] = app.item("History > secret balance", "", did("went"), false);
    }
    let look = desk.look("App");
    assert!(look.contains("Shop") && !look.contains("secret"), "{look}");
    let path = |path: &str| desk.does(&[("menu", path, "")]).text.replace(path, "it");
    let there = path("History > secret balance > x");
    assert_eq!(there, path("History > another balance > x"));
    // Nor by what the person was asked: the question has what is selected in it, wherever that is.
    let mut desk = app(Kind::Browser, widgets(), Vec::new());
    desk.caller = common::known(Caller::default());
    let out = desk.does(&[("click", "Share", "")]);
    let asked = desk.person.asked.lock().unwrap();
    assert!(asked.len() == 1 && asked[0].what.contains("secret"), "{asked:?}");
    assert!(
        out.text.contains("asked: more than you may see") && !out.text.contains("secret"),
        "{}",
        out.text
    );
}

#[test]
fn a_browsers_window_without_a_page_can_be_anyones() {
    let mut desk = app(Kind::Browser, vec![w(Role::Text, "").holds("Your secret code is 12")], Vec::new());
    desk.caller = Caller::default();
    let out = desk.engine.look(&desk.call(), Some("App"), None, None);
    assert!(out.failed && !out.text.contains("secret"), "{}", out.text);
    desk.person.yes.store(true, Ordering::SeqCst);
    assert!(desk.look("App").contains("secret"));
}
