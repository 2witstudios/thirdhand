//! What an "always" keeps is stored and shown in a list: no secret may be in it, and no two windows may give the same.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;

use common::Desk;
use hands::Role;
use hands::fake::{FakeApp, Widget, w};

/// What the "always" would keep that is offered for a click in a window with these, if it is.
fn kept(with: Vec<Widget>) -> Option<String> {
    let mut all = vec![w(Role::Window, "Form")];
    all.extend(with);
    all.push(w(Role::Button, "Zorp"));
    let desk = Desk::new(vec![FakeApp::new(1, "App", all)]);
    desk.does(&[("click", "Zorp", "")]);
    let asked = desk.person.asked.lock().unwrap();
    assert_eq!(asked.len(), 1);
    asked[0].always.as_ref().map(|r| r.exactly.clone().unwrap())
}

#[test]
fn no_rule_keeps_a_secret() {
    let holds = |name: &str| w(Role::Field, name).holds("4111 1111");
    for name in [
        "Card number",
        "Kreditkartennummer",
        "Security code",
        "One-time code",
        "Bestätigungscode",
        "CVV",
        "API token",
        "Secret key",
        "Código de verificación",
        "Numéro de carte",
        "验证码",
        "カード番号",
        "Password",
        "PIN",
        "IBAN",
    ] {
        assert_eq!(kept(vec![holds(name)]), None, "{name}");
        // Most forms of the system put the name in front.
        assert_eq!(kept(vec![w(Role::Text, name), holds("")]), None, "{name}, before it");
        assert_eq!(kept(vec![w(Role::Row, name).holds("4111 1111")]), None, "{name}, in a row");
    }
    // The system says that it hides this one, whatever it is called.
    let mut hides = w(Role::Field, "Zarf");
    assert!(kept(vec![hides.clone()]).is_some());
    hides.control.secure = true;
    assert_eq!(kept(vec![hides]), None);
    for name in ["Name", "Barcoded", "Phone", "Street", "Tokenville", "Keyboard"] {
        assert!(kept(vec![holds(name)]).is_some(), "{name}");
    }
}

/// Whatever a page calls its fields, and whatever is in them.
#[test]
fn no_two_windows_give_the_same() {
    let odd = [
        "a",
        "”",
        "“",
        "””",
        "”, in “New contact",
        "a” “b",
        "b” “a",
        "” field “a",
        ", this one",
        "a”, field “a",
        "\"",
        "''",
    ];
    let mut seen: BTreeMap<String, [&str; 4]> = BTreeMap::new();
    for n in 0..odd.len().pow(4) {
        // All that one field can be, and of two every seventh.
        if n >= odd.len().pow(2) && n % 7 != 0 {
            continue;
        }
        let of = |i: u32| odd[n / odd.len().pow(i) % odd.len()];
        let these = [of(0), of(1), of(2), of(3)];
        let fields = [(these[0], these[1]), (these[2], these[3])].map(|(l, v)| w(Role::Field, l).holds(v));
        if let Some(text) = kept(fields.into()) {
            let other = seen.insert(text.clone(), these);
            assert_eq!(other, None, "{these:?}: {text}");
        }
    }
    assert!(seen.len() > 500, "{}", seen.len());
}
