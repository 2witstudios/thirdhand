//! What an agent hears of a website without a yes, besides its name.

use super::*;

/// What `look` says at Full where the bank is closed, with these around its page.
fn told(own: Vec<Widget>) -> String {
    let widgets = [vec![w(Role::Page, "Bank").at(BANK)], own].concat();
    let desk = desk(Kind::Browser, widgets, full(vec![never(None, Some(site("bank.example.org")))]));
    desk.engine.look(&desk.call(), Some("App"), None, None).text
}

/// A page asks for something in a window of the browser's own, and the field there has the page's question for a name.
#[test]
fn a_pages_own_question_is_not_a_fields_name() {
    let out = told(vec![
        deep(w(Role::Dialog, "bank.example.org says"), 1),
        deep(w(Role::Field, "secret balance: overdrawn. Your PIN?"), 2),
    ]);
    assert!(!out.contains("secret"), "{out}");
}

/// Whether a button is on or chosen says something of the page, as whether it is off does.
#[test]
fn a_button_that_is_on_says_nothing_of_a_hidden_page() {
    let hears = |on: bool| {
        let mut details = w(Role::Checkbox, "Details");
        details.control.tick = Some(if on { hands::Tick::On } else { hands::Tick::Off });
        let mut more = w(Role::Button, "More");
        more.control.selected = on;
        told(vec![details, more])
    };
    assert_eq!(hears(true), hears(false));
}

/// Nor does how many things the browser shows because of it.
#[test]
fn a_hidden_page_that_opens_a_dialog_is_not_told_apart() {
    let dialog = vec![
        deep(w(Role::Dialog, "secret"), 1),
        deep(w(Role::Text, "secret"), 2),
        deep(w(Role::Button, "OK"), 2),
    ];
    assert_eq!(told(Vec::new()), told(dialog));
}

/// "The names of a browser's other tabs, its history and its menus are left out as long as any website is closed":
/// whatever they are made of. Some browsers show theirs as a page of their own, browser://history.
#[test]
fn a_history_is_left_out_whatever_it_is_made_of() {
    let mut told = Vec::new();
    for role in [Role::Row, Role::Option, Role::MenuItem, Role::Link, Role::Button, Role::Text] {
        for address in [None, Some("browser://history/")] {
            let item = w(role, "secret: your account is overdrawn");
            let item = address.map_or(item.clone(), |a| item.at(a));
            let page = address.map(|a| w(Role::Page, "History").at(a));
            let widgets =
                [vec![w(Role::Page, "Shop").at(SHOP)], page.into_iter().collect(), vec![item]].concat();
            let desk = desk(Kind::Browser, widgets, full(vec![never(None, Some(site("bank.example.org")))]));
            let out = desk.engine.look(&desk.call(), Some("App"), None, None).text;
            if out.contains("secret") {
                told.push(format!("{} in {}", role.word(), address.unwrap_or("the window")));
            }
        }
    }
    assert!(told.is_empty(), "{told:?}");
}

/// Whether anything changed on a page that it can't see.
#[test]
fn a_receipt_does_not_say_that_a_hidden_page_changed() {
    let receipt = |changes: bool| {
        let back = if changes { vec![Does::Say(3, "secret".into())] } else { Vec::new() };
        let widgets = vec![
            w(Role::Page, "Bank").at(BANK),
            w(Role::Text, "a").at(BANK),
            w(Role::Button, "Back").does(back),
        ];
        let desk = desk(Kind::Browser, widgets, full(vec![never(None, Some(site("bank.example.org")))]));
        desk.act("App", &click("Back")).text
    };
    assert_eq!(receipt(true), receipt(false));
}
