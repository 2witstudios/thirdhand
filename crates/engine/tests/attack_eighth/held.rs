//! What was tried and held.

use super::*;
use hands::fake::Twist;

/// Every way to a button that a rule closes, in an app and on a page, with each spelling of its name.
#[test]
fn a_closed_button_is_closed_by_every_way() {
    for label in ["Send", "SEND", "Send…", " send ", "Se\u{200b}nd", "Ｓend"] {
        for page in [false, true] {
            for step in [
                press("return"),
                press("space"),
                press("cmd+return"),
                click("e1"),
                json!([{"do": "open", "target": "e1"}]),
                press("cmd+shift+d"),
                json!([{"do": "menu", "target": "Message > Send"}]),
            ] {
                let button = does(w(Role::Button, label), "sent");
                let place = if page { site("example.com") } else { Where::App("test.app".into()) };
                let rule = Rule { control: Some("Send".into()), ..never(None, Some(place)) };
                let widgets =
                    if page { vec![button.at(SHOP), w(Role::Page, "Shop").at(SHOP)] } else { vec![button] };
                let desk = desk(if page { Kind::Browser } else { Kind::Ordinary }, widgets, full(vec![rule]));
                {
                    let mut world = desk.fake.world();
                    world.apps[0] = world.apps[0].clone().item(
                        "Message > Send",
                        "cmd+shift+d",
                        vec![Does::Record("sent".into())],
                        false,
                    );
                }
                desk.look("App");
                cursor(&desk, 2);
                let out = desk.act("App", &step);
                assert!(!ran(&desk) && out.text.contains("REFUSED"), "{label:?} {page} {step}: {}", out.text);
            }
        }
    }
}

/// A frame of a closed website, and a closed website around a frame.
#[test]
fn a_frame_needs_both() {
    for (inner, outer) in [(BANK, SHOP), (SHOP, BANK)] {
        let widgets = vec![
            w(Role::Page, "Outer").at(outer),
            does(w(Role::Button, "Search").framed(inner, outer), "x"),
            w(Role::Text, "secret").framed(inner, outer),
        ];
        let desk = desk(Kind::Browser, widgets, full(vec![never(None, Some(site("bank.example.org")))]));
        let out = desk.act("App", &click("Search"));
        assert!(!ran(&desk) && !out.text.contains("secret"), "{}", out.text);
    }
}

/// Every port, with and without encryption, and addresses with a name before the host.
#[test]
fn a_closed_website_is_closed_on_every_port() {
    for address in [
        "http://bank.example.org/",
        "https://bank.example.org:8443/",
        "http://bank.example.org:443/",
        "https://a:b@bank.example.org/",
        "blob:https://bank.example.org/1",
        "https://bank.example.org?x",
        "https://bank.example.org#x",
    ] {
        let widgets = vec![w(Role::Page, "Bank").at(address), w(Role::Text, "secret").at(address)];
        let desk = desk(Kind::Browser, widgets, full(vec![never(None, Some(site("bank.example.org")))]));
        let out = desk.engine.look(&desk.call(), Some("App"), None, None);
        assert!(!out.text.contains("secret"), "{address}: {}", out.text);
    }
}

/// Another button, or another website, just as it is used.
#[test]
fn nothing_is_swapped_between_the_check_and_the_click() {
    for twist in [None, Some(Twist::Swap("Delete everything".into())), Some(Twist::Lead(BANK.into()))] {
        for step in [click("Search"), press("return")] {
            let widgets = vec![w(Role::Page, "Shop").at(SHOP), does(w(Role::Button, "Search").at(SHOP), "x")];
            let desk = desk(Kind::Browser, widgets, asks(Vec::new()));
            cursor(&desk, 3);
            desk.fake.world().twists.extend(twist.clone().map(|t| (1, t)));
            desk.act("App", &step);
            assert_eq!(ran(&desk), twist.is_none(), "{twist:?} {step}");
        }
    }
}

/// While the person thinks, something else is filled in, chosen, asked for or paid.
#[test]
fn a_yes_is_for_what_the_question_showed() {
    struct Meanwhile<'a>(&'a hands::fake::Fake, Does);
    impl Ask for Meanwhile<'_> {
        fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
            self.0.world().by_itself(1, std::time::Duration::from_secs(1), self.1.clone());
            self.0.pass(std::time::Duration::from_secs(2));
            common::only_this(question)
        }
    }
    let changes = [
        Does::Say(2, "eve@example.org".into()),
        Does::Say(3, "$4,900".into()),
        Does::Rename(4, "Ben Moss".into()),
        Does::Lead(5, BANK.into()),
    ];
    for change in changes {
        let widgets = vec![
            w(Role::Field, "To").holds("ana@example.org"),
            w(Role::Text, "$49"),
            w(Role::Row, "Ana Silva"),
            does(w(Role::Button, "Send"), "sent"),
        ];
        let mut widgets = widgets;
        if matches!(change, Does::Lead(..)) {
            widgets = widgets.into_iter().map(|w| w.at(SHOP)).collect();
        }
        let desk = desk(Kind::Ordinary, widgets, asks(Vec::new()));
        let person = Meanwhile(&desk.fake, change.clone());
        let out = desk.engine.act(&Call { person: &person, ..desk.call() }, "App", &click("Send"));
        assert!(!ran(&desk), "{change:?}: {}", out.text);
    }
}

/// An address that says one host and goes to another, typed on a website that is allowed.
#[test]
fn an_odd_address_is_never_an_allowed_website() {
    for address in [
        "example.com@example.net",
        "https:example.com",
        "https://example.com\\@example.net",
        "example.com%2eevil.example",
        "javascript:alert(1)//example.com",
        "view-source:https://example.com",
        "example.com:8080",
        "http://example.com",
        "exam\u{200b}ple.com",
        "data:text/html,example.com",
        "example.com evil",
        "ехample.com",
        "example.com.",
    ] {
        let widgets = vec![w(Role::Field, "Address").holds(address), w(Role::Page, "Shop").at(SHOP)];
        let desk = desk(Kind::Browser, widgets, asks(Vec::new()));
        cursor(&desk, 2);
        assert_eq!(questions(&desk, &press("return")).len(), 1, "{address}");
    }
}

/// Rules that can't be read, each alone among good ones.
#[test]
fn an_odd_rule_refuses_the_call() {
    let whole = |rule: Value| json!({"layers": [{"who": "machine", "name": "a", "level": "full", "rules": [{"id": "ok", "what": "pay", "answer": "never"}, rule]}]});
    for rule in [
        json!({"id": "a", "site": "Bank.example", "answer": "never"}),
        json!({"id": "a", "site": "bank.example.", "answer": "never"}),
        json!({"id": "a", "site": "https://bank.example", "answer": "never"}),
        json!({"id": "a", "site": "bank.example:443", "answer": "never"}),
        json!({"id": "a", "site": "bank.example/", "answer": "never"}),
        json!({"id": "a", "site": "bänk.example", "answer": "never"}),
        json!({"id": "a", "site": "*.com", "answer": "never"}),
        json!({"id": "a", "site": "a.*.example", "answer": "never"}),
        json!({"id": "a", "site": " bank.example", "answer": "never"}),
        json!({"id": "a", "site": "0x7f.1", "answer": "never"}),
        json!({"id": "a", "site": null, "what": "pay", "answer": "never"}),
        json!({"id": "a", "what": "Pay", "answer": "never"}),
        json!({"id": "a", "what": "pay", "answer": "Never"}),
        json!({"id": "a", "what": "pay", "answer": "never", "until": "2026-12-31"}),
        json!({"id": "a", "what": "pay", "answer": "never", "until": "2026-02-30T00:00:00Z"}),
        json!({"id": "a", "what": "pay", "answer": "never", "untill": "2026-12-31T00:00:00Z"}),
        json!({"id": "a", "what": "pay", "answer": "allow", "times": 1}),
        json!({"id": "a", "control": "Send", "answer": "never"}),
        json!({"id": "a", "control": "Send", "app": "b", "what": "send", "answer": "allow"}),
        json!({"id": "a", "answer": "never"}),
        json!({"what": "pay", "answer": "never"}),
        json!("never"),
    ] {
        assert!(Caller::read(&whole(rule.clone())).is_err(), "{rule}");
    }
    assert!(Caller::read(&whole(json!({"id": "a", "site": "bank.example", "answer": "never"}))).is_ok());
}
