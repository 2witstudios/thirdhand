//! Ways in which what the agent chose was lost before the button that commits it, found by reading `held.rs`.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::Desk;
use common::form::{SAVE, asks, does, hide, list, on, page, save};
use engine::risk::Risk;
use hands::fake::{Does, FakeApp, w};
use hands::{Id, Role};

/// Another list that changes in the same step isn't the one that was chosen in.
#[test]
fn another_of_its_kind_shows_nothing_of_it() {
    for other in [Role::MenuButton, Role::Popup] {
        let visibility = w(Role::MenuButton, "Visibility")
            .offers(&["Private", "Public"])
            .does(vec![Does::Say(3, "Options".into()), Does::Say(4, "New".into())]);
        let desk = page(vec![visibility.holds("Options"), w(other, "Status").holds("Old"), save()]);
        does(&desk, &[("choose", "Visibility", "Public")]);
        assert_eq!(asks(&desk, &[SAVE]), 1, "{other:?}");
    }
}

/// The option said more than the list does once it was chosen.
#[test]
fn a_list_that_says_less_keeps_what_the_option_said() {
    let options = ["Private", "Public, anyone can see it"];
    let short = w(Role::Popup, "Visibility").offers(&options).does(vec![Does::Say(3, "PUB".into())]);
    let desk = page(vec![short, save()]);
    let _ = desk.does(&[("choose", "Visibility", options[1])]);
    assert_eq!(asks(&desk, &[SAVE]), 1);
    // It is set back like any other.
    let desk = page(vec![list("Visibility"), save()]);
    does(&desk, &[("choose", "Visibility", "Public"), ("choose", "Visibility", "Private")]);
    assert_eq!(asks(&desk, &[SAVE]), 0);
}

/// A button called Save can have a list beside it, and be in one.
#[test]
fn a_save_with_a_list_commits() {
    let many: Vec<String> = (0..14).map(|n| format!("Zorp {n}")).collect();
    let mut long: Vec<&str> = many.iter().map(String::as_str).collect();
    long.push("Save");
    for (named, options, steps) in [
        ("File", vec!["Save", "Print"], &[("choose", "File", "Save")][..]),
        ("Save", vec!["Refresh", "Print"], &[("choose", "Save", "Refresh")]),
        ("Save", vec!["Zorp", "Print"], &[("choose", "Save", "Zorp")]),
        ("File", long, &[("press", "return", "")]),
    ] {
        for chosen in [false, true] {
            // In an app's own window nothing but its name says that it commits something.
            let widgets = vec![
                w(Role::Window, "Shop"),
                w(Role::Text, "Stock"),
                w(Role::Checkbox, "Public"),
                w(Role::MenuButton, named).offers(&options),
            ];
            let mut desk = Desk::new(vec![FakeApp::new(1, "Shop", widgets)]);
            desk.caller = common::here();
            desk.person.yes.store(true, Ordering::SeqCst);
            if chosen {
                does(&desk, &[("click", "Public", "")]);
            }
            desk.fake.world().apps[0].focus = Some(Id(1004));
            desk.fake.world().apps[0].widgets[2].hidden = true;
            if steps[0].0 == "press" {
                // The list is open, and nobody can tell which of so many is marked.
                desk.fake.world().by_itself(1, Duration::ZERO, Does::Unfold(4));
            }
            asks(&desk, steps);
            let asked = desk.person.asked.lock().unwrap();
            let publishes = asked.iter().any(|q| q.risk == Risk::Publish);
            assert_eq!(publishes, chosen, "{named} {steps:?}: {asked:?}");
        }
    }
}

/// In a page anything can call itself a list, so to show it can be to press it.
#[test]
fn a_save_that_a_page_calls_a_list_commits() {
    for name in ["Save", "Zorp", "Refresh"] {
        let desk = page(vec![w(Role::Checkbox, "Public"), w(Role::MenuButton, name).offers(&["Print"])]);
        assert_eq!(asks(&desk, &[("click", name, "")]), 0, "{name}");
        does(&desk, &[("click", "Public", "")]);
        assert_eq!(asks(&desk, &[("click", name, "")]), usize::from(name != "Refresh"), "{name}");
    }
}

/// What the person set otherwise between two calls is no longer what the agent chose.
#[test]
fn what_the_person_changed_counts_as_it_is_now() {
    let desk = page(vec![list("Visibility"), save()]);
    does(&desk, &[("choose", "Visibility", "Public")]);
    desk.fake.world().by_itself(1, Duration::ZERO, Does::Say(3, "Private".into()));
    assert_eq!(asks(&desk, &[SAVE]), 0);
    desk.fake.world().by_itself(1, Duration::ZERO, Does::Say(3, "Unlisted".into()));
    does(&desk, &[("choose", "Visibility", "Public")]);
    assert_eq!(asks(&desk, &[SAVE]), 1);
}

/// Once it is set back it counts no more, wherever it is by then.
#[test]
fn what_was_set_back_is_so_out_of_sight_too() {
    let desk = page(vec![list("Visibility"), save()]);
    does(&desk, &[("choose", "Visibility", "Public"), ("choose", "Visibility", "Private")]);
    hide(&desk, 3, true);
    assert_eq!(asks(&desk, &[SAVE]), 0);
}

/// The page can turn something off because of a step, and that is a choice like turning it on.
#[test]
fn what_the_page_turns_off_counts() {
    let all = w(Role::Checkbox, "Everywhere").does(vec![Does::Flip(4)]);
    let desk = page(vec![all, on(w(Role::Checkbox, "Public")), save()]);
    does(&desk, &[("click", "Everywhere", "")]);
    assert_eq!(asks(&desk, &[SAVE]), 1);
}

/// "Delete" from a button's list is done at once, also if it is clicked in the open list.
#[test]
fn what_is_done_at_once_is_not_held_by_any_way() {
    for (option, asked) in [("Delete", 0), ("Public", 1)] {
        let more = w(Role::MenuButton, "More").offers(&["Private", "Public", "Delete"]);
        let desk = page(vec![more, save()]);
        does(&desk, &[("click", "More", ""), ("click", option, "")]);
        assert_eq!(asks(&desk, &[SAVE]), asked, "{option}");
    }
}

/// A row that a page drew for its list is away long before somebody goes to another address.
#[test]
fn another_address_ends_what_was_away_already() {
    let rows = [w(Role::Row, "Public").does(vec![Does::Show(3, false)]), save()];
    let desk = page([rows.to_vec(), vec![w(Role::Combo, "Address")]].concat());
    let _ = desk.does(&[("click", "Public", "")]);
    assert_eq!(asks(&desk, &[SAVE]), 1);
    desk.fake.world().apps[0].focus = Some(Id(1005));
    does(&desk, &[("type", "Address", "example.com/orders"), ("press", "return", "")]);
    assert_eq!(asks(&desk, &[SAVE]), 0);
}

/// The words for everybody are known as such.
#[test]
fn everyone_is_public() {
    for (option, asked) in
        [("Everyone", 1), ("Anyone with the link", 1), ("Jeder", 1), ("Tout le monde", 1), ("Only me", 0)]
    {
        let desk = page(vec![w(Role::Popup, "Who can see it").offers(&["Me", option]), save()]);
        does(&desk, &[("choose", "Who can see it", option)]);
        assert_eq!(asks(&desk, &[SAVE]), asked, "{option}");
    }
    let desk = page(vec![on(w(Role::Checkbox, "Reply to everyone")), save()]);
    hide(&desk, 3, false);
    assert_eq!(asks(&desk, &[SAVE]), 0);
}
