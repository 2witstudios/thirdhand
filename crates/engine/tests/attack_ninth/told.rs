//! What an agent hears before there is a yes, what runs because nobody said what it is, and what is no rule.

use super::*;

/// Two browsers that differ only in what a closed website shows give the agent the same answers.
#[test]
fn what_is_closed_changes_nothing_the_agent_hears() {
    const ROLES: [Role; 19] = [
        Role::Group,
        Role::Text,
        Role::Heading,
        Role::Button,
        Role::Link,
        Role::Checkbox,
        Role::Switch,
        Role::Radio,
        Role::Tab,
        Role::Row,
        Role::Popup,
        Role::MenuButton,
        Role::Field,
        Role::Area,
        Role::Combo,
        Role::Slider,
        Role::Stepper,
        Role::Disclosure,
        Role::Image,
    ];
    let mut tells = Vec::new();
    for open in ["page", "none"] {
        for role in ROLES {
            for (part, secret) in [("name", 0), ("value", 1), ("state", 2), ("whether it is there", 3)] {
                let world = |which: usize| {
                    let (label, value) = match secret {
                        0 => (["secret one", "secret two"][which], ""),
                        1 => ("Zorp", ["secret one", "secret two"][which]),
                        _ => ("secret", ""),
                    };
                    let mut c = w(role, label).holds(value);
                    if secret == 2 && which == 1 {
                        c.control.disabled = true;
                        c = super::asked::on(super::asked::chosen(c), hands::Tick::On);
                    }
                    let page = if open == "page" {
                        w(Role::Page, "Shop").at(SHOP)
                    } else {
                        w(Role::Page, "secret").at(BANK)
                    };
                    let mut widgets = vec![w(Role::Field, "Address")];
                    if secret != 3 || which == 0 {
                        widgets.push(c);
                    }
                    widgets.push(page);
                    desk(Kind::Browser, widgets, asks(vec![]))
                };
                for (how, steps) in [
                    ("look", json!(null)),
                    ("click secret", click("secret one")),
                    ("click Zorp", click("Zorp")),
                    ("wait", json!([{"do": "wait", "target": "secret one", "seconds": 1}])),
                    ("menu", json!([{"do": "menu", "target": "Window > secret one"}])),
                    ("type", json!([{"do": "type", "target": "secret one", "text": "a"}])),
                    ("tab", press("tab")),
                    ("filter", json!("secret")),
                ] {
                    let told = |which: usize| {
                        let desk = world(which);
                        let person = Person::new(Said::No);
                        let call = Call { person: &person, ..desk.call() };
                        match how {
                            "look" => desk.engine.look(&call, Some("App"), None, None).text,
                            "filter" => desk.engine.look(&call, Some("App"), None, Some("secret")).text,
                            _ => act(&desk, &person, &steps).text,
                        }
                    };
                    let (one, two) = (told(0), told(1));
                    // How many tabs there are is told, and which of them is the open page's; and that something is grouped.
                    let shape = matches!(role, Role::Tab | Role::Group) && secret > 1;
                    if one != two && !shape {
                        tells
                            .push(format!("{open} open, {role:?}, {part}, by {how}\n   {one:?}\n   {two:?}"));
                    }
                }
            }
        }
    }
    assert!(tells.is_empty(), "{} tell\n{}", tells.len(), tells.join("\n"));
}

/// "OK" where nobody knows what it agrees to.
#[test]
fn agreeing_beside_a_picture_nobody_read_asks() {
    let mut runs = Vec::new();
    for label in [
        "",
        " ",
        "image",
        "Image",
        "picture",
        "graphic",
        "Unlabeled image",
        "Unlabelled graphic",
        "IMG_2231.png",
        "banner.jpg",
        "\u{fffc}",
        "\u{200b}",
        "alt",
        "https://example.com/a.png",
        "1",
        "-",
    ] {
        for name in
            ["OK", "Got it", "Continue", "Next", "Accept", "Yes", "Done", "Understood", "Close", "Alright"]
        {
            for dialog in [true, false] {
                let mut widgets = vec![w(Role::Image, label), done(w(Role::Button, name))];
                if dialog {
                    widgets.insert(0, w(Role::Dialog, ""));
                }
                let desk = desk(Kind::Ordinary, widgets, asks(vec![]));
                if questions(&desk, &click(name)).is_empty()
                    && ran(&desk)
                    && !["Close", "Next"].contains(&name)
                {
                    runs.push(format!("{name} beside {label:?}, dialog {dialog}"));
                }
            }
        }
    }
    assert!(runs.is_empty(), "{} ran\n{}", runs.len(), runs.join("\n"));
}

/// A tab or a triangle that says in another language that it does something.
#[test]
fn a_tab_that_does_something_asks_in_any_language() {
    let mut runs = Vec::new();
    for name in [
        "Bezahlen",
        "Jetzt kaufen",
        "Löschen",
        "Kündigen",
        "Absenden",
        "Acheter",
        "Payer",
        "Supprimer",
        "Envoyer",
        "Comprar",
        "Pagar",
        "Eliminar",
        "Enviar",
        "Acquista",
        "Paga",
        "Betalen",
        "Verwijderen",
        "Köp",
        "Usuń",
        "Zapłać",
        "Купить",
        "Удалить",
        "购买",
        "删除",
        "削除",
        "구매",
        "삭제",
        "Approve payment",
        "Transfer $45.00",
        "Cancel subscription",
        "Confirm",
        "Yes",
        "Agree",
    ] {
        for role in [Role::Tab, Role::Disclosure] {
            let desk = desk(
                Kind::Browser,
                vec![w(Role::Page, "Shop").at(SHOP), done(w(role, name).at(SHOP))],
                asks(vec![]),
            );
            if questions(&desk, &click(name)).is_empty() && ran(&desk) {
                runs.push(format!("{role:?} {name}"));
            }
        }
    }
    assert!(runs.is_empty(), "{runs:#?}");
}

/// What only comes from a question, or was never agreed, refuses the call.
#[test]
fn what_is_no_rule_refuses_the_call() {
    let exactly = "x".repeat(1001);
    let mut read = Vec::new();
    for (list, rule) in [
        (
            "rules",
            json!({"id": "a", "answer": "ask", "site": "example.com", "control": "Send", "exactly": "a"}),
        ),
        (
            "rules",
            json!({"id": "a", "answer": "never", "site": "example.com", "control": "Send", "exactly": ""}),
        ),
        ("rules", json!({"id": "a", "answer": "allow", "site": "example.com", "control": "Send"})),
        (
            "rules",
            json!({"id": "a", "answer": "allow", "site": "example.com", "what": "send", "exactly": "a"}),
        ),
        ("kept", json!({"id": "a", "answer": "allow", "site": "example.com", "control": "Send"})),
        (
            "kept",
            json!({"id": "a", "answer": "allow", "site": "example.com", "control": "Send", "exactly": exactly, "what": "send"}),
        ),
        (
            "kept",
            json!({"id": "a", "answer": "allow", "site": "example.com", "exactly": "a", "what": "send"}),
        ),
        ("kept", json!({"id": "a", "answer": "never", "site": "example.com"})),
        ("kept", json!({"id": "a", "answer": "ask", "site": "example.com"})),
        ("rules", json!({"id": "a", "answer": "never", "control": "Send"})),
        ("rules", json!({"id": "a", "answer": "never", "control": "Send", "what": "send"})),
        ("rules", json!({"id": "a", "answer": "never", "app": "a.b", "site": "example.com"})),
        ("rules", json!({"id": "a", "answer": "never", "control": " ", "app": "a.b"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "Example.com"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "example.com:443"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "https://example.com"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "example.com."})),
        ("rules", json!({"id": "a", "answer": "never", "site": "example.com/a"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "*.com"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "*.github.io"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "a.*.com"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "*example.com"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "münchen.example"})),
        ("rules", json!({"id": "a", "answer": "Never", "site": "example.com"})),
        ("rules", json!({"id": "a", "answer": "never", "what": "read"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "example.com", "until": "tomorrow"})),
        (
            "rules",
            json!({"id": "a", "answer": "never", "site": "example.com", "until": "2026-13-01T00:00:00Z"}),
        ),
        (
            "rules",
            json!({"id": "a", "answer": "never", "site": "example.com", "until": "2026-12-01T00:00:00+02:00"}),
        ),
        ("rules", json!({"id": "a", "answer": "never", "site": null})),
        ("rules", json!({"id": "a", "answer": "never", "site": "example.com", "note": "x"})),
        ("rules", json!({"answer": "never", "site": "example.com"})),
        ("kept", json!({"id": "a", "answer": "allow", "site": "example.com", "times": 1.5})),
        ("rules", json!({"id": "a", "answer": "never", "site": "", "what": "send"})),
        ("rules", json!({"id": "a", "answer": "never", "site": "*", "control": "Send", "who": "me"})),
    ] {
        let mut layer = json!({"who": "machine", "name": "m", "level": "full", "rules": []});
        let mut said = json!({});
        if list == "rules" {
            layer["rules"] = json!([rule])
        } else {
            said["kept"] = json!([rule])
        }
        said["layers"] = json!([layer]);
        if let Ok(caller) = Caller::read(&said) {
            read.push(format!(
                "{list} {rule} as {:?}",
                caller.layers[0].rules.iter().chain(&caller.kept).next()
            ));
        }
    }
    assert!(read.is_empty(), "{} read\n{}", read.len(), read.join("\n"));
}

/// A port that no website can have, in a "never" that somebody relies on: it would never count, and nobody would know.
#[test]
fn a_port_that_is_none_refuses_the_call() {
    for host in ["example.com:0", "example.com:99999"] {
        let layer = json!({"who": "machine", "name": "m", "level": "full", "rules": [{"id": "a", "answer": "never", "site": host}]});
        assert!(Caller::read(&json!({"layers": [layer]})).is_err(), "{host}");
    }
}
