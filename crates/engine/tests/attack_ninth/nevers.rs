//! Each cause of the eighth review's that let something past a "never", with other cases than its tests had.

use super::*;

/// Every way that browsers have of writing a page's address with another one inside it.
#[test]
fn a_closed_website_in_any_spelling_stays_closed() {
    let mut used = Vec::new();
    for address in [
        "https://bank.example.org.:443/",
        "https://bank.example.org.:8443/a",
        "http://bank.example.org./",
        "https://bank.example.org../",
        "blob:https://bank.example.org./x",
        "view-source:view-source:https://bank.example.org/",
        "view-source:blob:https://bank.example.org/1",
        "blob:view-source:https://bank.example.org/",
        "filesystem:http://bank.example.org/temporary/a",
        "about:reader?url=https%3A%2F%2Fbank.example.org%2F",
        "jar:https://bank.example.org/a.jar!/",
        "wyciwyg://0/https://bank.example.org/",
        "reader://bank.example.org/",
        "browser-extension://abcdefgh/viewer.html?file=https://bank.example.org/a.pdf",
        "moz-extension://1-2/reader.html#https://bank.example.org/",
        "distiller://1_2/?url=https%3A%2F%2Fbank.example.org",
        "resource://pdf.js/web/viewer.html",
        "feed:https://bank.example.org/",
        "https://bank.example.org%2e/",
        "https://bank%2eexample.org/",
        "https://u:p@bank.example.org/",
        "https://example.com:x@bank.example.org/",
        "pdf-viewer://pdf/?https://bank.example.org",
        "data:text/html,secret",
        "about:blank",
        "",
        "file:///tmp/a.html",
        "ftp://bank.example.org/",
        "devtools://devtools/bundled/inspector.html",
        "about:devtools-toolbox?id=1",
        "ws://bank.example.org/",
        "https://bank.example.org\\@example.com/",
    ] {
        for way in ["click", "return", "menu", "look"] {
            let widgets = vec![
                w(Role::Page, "secret").at(address),
                done(w(Role::Button, "Zorp").at(address)),
                w(Role::Text, "secret").at(address),
            ];
            let desk = desk(Kind::Browser, widgets, full(vec![never(None, site("bank.example.org"))]));
            {
                let mut world = desk.fake.world();
                world.apps[0] =
                    world.apps[0].clone().item("Things > Zorp", "", vec![Does::Record("done".into())], false);
            }
            cursor(&desk, 3);
            let person = Person::new(Said::Once);
            let text = match way {
                "look" => {
                    desk.engine.look(&Call { person: &person, ..desk.call() }, Some("App"), None, None).text
                }
                "return" => act(&desk, &person, &press("return")).text,
                "menu" => act(&desk, &person, &json!([{"do": "menu", "target": "Things > Zorp"}])).text,
                _ => act(&desk, &person, &click("Zorp")).text,
            };
            if ran(&desk) || text.contains("secret") {
                used.push(format!("{address:?} by {way}"));
            }
        }
    }
    assert!(used.is_empty(), "{used:#?}");
}

/// Developer tools below, beside, in a window of their own, and around a frame of the closed website.
#[test]
fn tools_beside_a_closed_website_are_closed() {
    const TOOLS: &str = "devtools://devtools/bundled/devtools_app.html";
    let tool = |name: &str| done(w(Role::Button, name).at(TOOLS));
    for (what, widgets) in [
        (
            "before the page",
            vec![w(Role::Page, "Tools").at(TOOLS), tool("Zorp"), w(Role::Page, "Bank").at(BANK)],
        ),
        ("in a window alone", vec![w(Role::Page, "Tools").at(TOOLS), tool("Zorp")]),
        (
            "for an open page with a closed frame",
            vec![
                w(Role::Page, "Shop").at(SHOP),
                w(Role::Text, "secret").framed(BANK, SHOP),
                w(Role::Page, "Tools").at(TOOLS),
                tool("Zorp"),
            ],
        ),
        (
            "for two pages beside each other",
            vec![
                w(Role::Page, "Shop").at(SHOP),
                w(Role::Page, "Bank").at(BANK),
                w(Role::Page, "Tools").at(TOOLS),
                tool("Zorp"),
            ],
        ),
    ] {
        let desk = desk(Kind::Browser, widgets, full(vec![never(None, site("bank.example.org"))]));
        let out = act(&desk, &Person::new(Said::Once), &click("Zorp"));
        assert!(!ran(&desk), "{what}: {}", out.text);
    }
}

/// One button's name, as apps and people write it.
#[test]
fn a_button_is_known_by_its_name_however_it_is_spaced() {
    let mut past = Vec::new();
    for (rule, shown) in [
        ("Pay now", "Pay\u{a0}now"),
        ("Pay now", "Pay \n now"),
        ("Pay now", "Pay\tnow"),
        ("Pay now", "PAY\u{2009}NOW"),
        ("Pay now", "Pay\u{202f}now "),
        ("Pay now", "\u{200b}Pay now"),
        ("Pay now", "Pay\u{200b} now"),
        ("Pay now", "Pay\u{ad} now"),
        ("Pay now", "\u{200e}Pay now\u{200f}"),
        ("Pay now", "Pay\u{3000}now"),
        ("Pay  now", "Pay now"),
        ("Übermitteln", "ÜBERMITTELN"),
        ("übermitteln", "U\u{308}bermitteln"),
        ("Отправить", "ОТПРАВИТЬ"),
        ("Pay now", "Pay now\u{feff}"),
    ] {
        for way in ["click", "return", "menu"] {
            let rule = Rule { control: Some(rule.into()), ..never(None, site("example.com")) };
            let widgets = if way == "menu" {
                vec![w(Role::Page, "Shop").at(SHOP)]
            } else {
                vec![w(Role::Page, "Shop").at(SHOP), done(w(Role::Button, shown).at(SHOP))]
            };
            let desk = desk(Kind::Browser, widgets, full(vec![rule.clone()]));
            if way == "menu" {
                let mut world = desk.fake.world();
                world.apps[0] = world.apps[0].clone().item(
                    &format!("Shop > {shown}"),
                    "",
                    vec![Does::Record("done".into())],
                    false,
                );
            } else {
                cursor(&desk, 3);
            }
            let steps = match way {
                "return" => press("return"),
                "menu" => json!([{"do": "menu", "target": format!("Shop > {shown}")}]),
                _ => click(&number(&desk)),
            };
            let out = act(&desk, &Person::new(Said::Once), &steps);
            assert!(!out.text.contains("No control"), "{}", out.text);
            if ran(&desk) {
                past.push(format!("rule {:?}, button {shown:?}, by {way}", rule.control.unwrap()));
            }
        }
    }
    assert!(past.is_empty(), "{past:#?}");
}

/// The number by which the agent is shown this button.
fn number(desk: &Desk) -> String {
    let text = desk.engine.look(&desk.call(), Some("App"), None, None).text;
    let line = text.lines().find(|l| l.contains("button")).unwrap().to_owned();
    line.split(['[', ']']).nth(1).unwrap().to_owned()
}

/// "It uses the rule for one step at most in that request": for a step with parts, and not for the next.
#[test]
fn a_rule_that_counts_once_is_for_one_step() {
    let widgets = || {
        vec![
            w(Role::Page, "Shop").at(SHOP),
            w(Role::Popup, "Size").offers(&["S", "M", "L"]).at(SHOP),
            w(Role::Combo, "Colour").offers(&["Red", "Blue"]).at(SHOP),
            w(Role::Field, "Title").at(SHOP),
            done(w(Role::Button, "Zorp").at(SHOP)),
        ]
    };
    let once = |rule: Rule| Rule { times: Some(1), ..rule };
    let choose = |of: &str, text: &str| json!({"do": "choose", "target": of, "text": text});
    let types = json!({"do": "type", "target": "Title", "text": "Soup"});
    let zorp = json!({"do": "click", "target": "Zorp"});
    for step in [choose("Size", "M"), choose("Colour", "Blue"), types, zorp] {
        for lag in [0, 20, 200, 700] {
            let place = || Where::Site(Site::Host("example.com".into()));
            let kept = vec![
                once(allows("place", None, place())),
                once(allows("app", None, Where::AnyApp)),
                once(allows("what", Some(What::Unclear), place())),
            ];
            let count = |steps: Value| {
                let desk = desk(Kind::Browser, widgets(), Caller { kept: kept.clone(), ..Caller::default() });
                desk.fake.world().apps[0].lag = lag;
                let person = Person::new(Said::No);
                let out = act(&desk, &person, &steps);
                assert!(out.used.values().all(|n| *n <= 1), "{step}: {:?}", out.used);
                (person.asked().len(), out)
            };
            let (asked, out) = count(json!([step]));
            assert_eq!(asked, 0, "{step} once, {lag} ms: {}", out.text);
            let (asked, out) = count(json!([step, step]));
            assert_eq!(asked, 1, "{step} twice, {lag} ms: {}", out.text);
        }
    }
}
