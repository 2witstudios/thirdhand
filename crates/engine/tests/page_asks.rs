//! A page's question in the browser's own field, told from the field for addresses beside it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/pageless.rs"]
mod pageless;

use engine::risk::Risk;
use engine::rules::Level;
use hands::Role;
use hands::fake::{Widget, w};
use pageless::*;

/// The windows #112 recorded, with the page's question open: names, roles and order are the recording's, and that each
/// group stands around what follows it comes from how the hands read. One browser calls the group by the
/// question (`by_text`), and the hands tell no group without a name, so one that asks nothing has it all in the window.
fn recorded(by_text: bool, says: &str, asks: bool, page_shows: bool) -> Vec<Widget> {
    let at = |depth, role, label: &str| does(w(role, label), depth);
    let mut all = vec![w(Role::Window, "Asks")];
    let mut question = Vec::new();
    let inner = if by_text { u8::from(!says.is_empty()) } else { 2 };
    if by_text {
        question.extend((!says.is_empty()).then(|| at(1, Role::Group, says)));
        question.push(at(inner + 1, Role::Text, "From “http://bank.example”:"));
        question.push(at(inner + 1, Role::Area, "").holds(says));
        question.extend(["Cancel", "OK"].map(|b| at(inner + 1, Role::Button, b)));
        question.extend(asks.then(|| at(inner + 1, Role::Field, "").holds("preset")));
        all.append(&mut question);
        all.extend(["show sidebar", "Go back", "Go forward"].map(|b| at(1, Role::Button, b)));
        all.push(at(1, Role::Field, "smart search field").holds("bank.example"));
        all.extend(["Reload this page", "Share", "New Tab"].map(|b| at(1, Role::Button, b)));
    } else {
        all.push(at(1, Role::Group, "Asks - Browser"));
        all.extend(["Back", "Forward", "Reload"].map(|b| at(2, Role::Button, b)));
        all.push(at(2, Role::Field, "Address and search bar").holds("bank.example"));
        all.push(at(2, Role::Button, "New Tab"));
        all.extend([at(2, Role::Group, "bank.example says"), at(3, Role::Heading, "bank.example says")]);
        all.extend(asks.then(|| at(3, Role::Field, says).holds("preset")));
        all.extend(["Cancel", "OK"].map(|b| at(3, Role::Button, b)));
    }
    all.extend(page_shows.then(page));
    all
}

/// The field for addresses stays one beside such a question, in a window as small as they are, and whether the question
/// has a field of its own or is only to be agreed to.
#[test]
fn an_address_beside_a_question_is_one() {
    for (by_text, name) in [(true, "smart search field"), (false, "Address and search bar")] {
        for (says, asks) in [(ASKS, true), (ASKS, false), ("", true), ("", false)] {
            let desk = desk(Level::Full, recorded(by_text, says, asks, true));
            let id = desk.fake.world().apps[0]
                .widgets
                .iter()
                .find(|w| w.control.label == name)
                .unwrap()
                .control
                .id;
            desk.fake.world().apps[0].focus = Some(id);
            let out = desk.does(&[RETURN]);
            let never = desk.fake.world().journal.is_empty() && out.text.contains("bank.example");
            assert!(never, "{name} {says:?} {asks}: {}", out.text);
        }
    }
}

/// And the question's own is told from it there.
#[test]
fn a_question_beside_an_address_is_one() {
    for by_text in [true, false] {
        for says in [ASKS, "Address and search bar", ""] {
            let desk = at_field(desk(Level::Ask, recorded(by_text, says, true, true)));
            let id = desk.fake.world().apps[0]
                .widgets
                .iter()
                .find(|w| w.control.value == "preset")
                .unwrap()
                .control
                .id;
            desk.fake.world().apps[0].focus = Some(id);
            desk.does(&[RETURN]);
            let asked = desk.person.asked.lock().unwrap();
            assert!(asked.len() == 1 && asked[0].risk == Risk::Send, "{by_text} {says:?}: {asked:?}");
        }
    }
}

/// A window without buttons of its own, as a page can open one, and a question that has only to be agreed to. And one in a
/// dialog, whose buttons stand in a row of their own beside another.
#[test]
fn a_question_is_told_by_what_stands_around_it_alone() {
    let at = |depth, role, label: &str| does(w(role, label), depth);
    let buttons = |depth| ["Cancel", "OK"].map(|b| at(depth, Role::Button, b));
    let mut small = vec![w(Role::Window, "Shop"), w(Role::Field, "smart search field").holds("bank.example")];
    small.push(at(1, Role::Group, "Go on?"));
    small.extend(buttons(2));
    let small = at_field(desk(Level::Full, [small, vec![page()]].concat()));
    let out = small.does(&[RETURN]);
    assert!(stopped(&small, &out), "{}", out.text);

    let mut asks = vec![at(1, Role::Dialog, "bank.example says"), at(2, Role::Field, "Address")];
    asks.extend([at(2, Role::Button, "Help"), at(2, Role::Group, "Answers")]);
    asks.extend(buttons(3));
    let asks = at_field(desk(Level::Ask, [bar("shop.example"), asks, vec![page()]].concat()));
    asks.does(&[RETURN]);
    let asked = asks.person.asked.lock().unwrap();
    assert!(asked.len() == 1 && asked[0].risk == Risk::Send, "{asked:?}");
}

/// A page's words are its own there too, whatever they are.
#[test]
fn what_a_closed_page_asks_is_not_told() {
    for says in ["What is your address?", "The address is 12 Mill Lane"] {
        for page_shows in [false, true] {
            let mut all = recorded(false, says, true, page_shows);
            all.iter_mut()
                .filter(|w| w.control.in_page())
                .for_each(|w| *w = self::w(Role::Page, "Bank").at("https://bank.example/"));
            let out = desk(Level::Full, all).does(&[("wait", "Back", "")]);
            assert!(!out.text.contains(says) && out.text.contains("Address and search bar"), "{}", out.text);
        }
    }
}

/// The page's own fields are the page's, also if they have no name and such a question has none.
#[test]
fn a_field_in_the_page_is_no_question_of_the_browsers() {
    let mut all = recorded(true, "", true, true);
    all.push(does(w(Role::Button, "Saved password"), 1));
    all.extend([page(), does(w(Role::Field, "").at(SHOP), 2)]);
    let desk = desk(Level::Full, all).without_never();
    let id = desk.fake.world().apps[0].widgets.last().unwrap().control.id;
    desk.fake.world().apps[0].focus = Some(id);
    let out = desk.does(&[("press", "x", "")]);
    assert!(!out.text.contains("doesn't type passwords"), "{}", out.text);
}
