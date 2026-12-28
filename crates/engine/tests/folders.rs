//! A click on a row that is called like a folder only shows what is in it, where its list shows itself as one to look into.
//! Under "Move to" the same click moves something there.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::Desk;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use hands::Role;
use hands::fake::{Does, FakeApp, Widget, w};

fn chosen(mut row: Widget) -> Widget {
    row.control.selected = true;
    row
}

fn window(title: &str) -> Vec<Widget> {
    vec![w(Role::Window, title)]
}

/// A list of these with the first one chosen.
fn list(names: &[&str]) -> Vec<Widget> {
    let mut rows: Vec<Widget> = names.iter().map(|name| w(Role::Row, name)).collect();
    rows[0] = chosen(rows[0].clone());
    rows
}

/// How often a click on the row asks in a window with all this.
fn click(all: Vec<Widget>, row: &str) -> usize {
    let desk = Desk::new(vec![FakeApp::new(1, "App", all.clone())]);
    desk.does(&[("click", row, "")]);
    let asked = desk.person.asked.lock().unwrap().len();
    // At Full nobody is asked, and "delete: never" stops what is asked about here.
    if row == "Trash" {
        let mut desk = Desk::new(vec![FakeApp::new(1, "App", all)]);
        desk.caller = Caller::at(Level::Full);
        let never = Rule { answer: Answer::Never, ..common::allows("no", Some(What::Delete), Where::AnyApp) };
        desk.caller.layers[0].rules.push(never);
        let out = desk.does(&[("click", row, "")]);
        assert_eq!(desk.fake.world().journal.is_empty(), asked > 0, "{}", out.text);
    }
    asked
}

fn asks(before: Vec<Widget>, row: &str) -> usize {
    click([before, list(&["Zorp", row, "Quux"])].concat(), row)
}

#[test]
fn a_folder_is_looked_into() {
    for name in [
        "Inbox",
        "Trash",
        "Sent",
        "Recently Deleted",
        "Drafts (2)",
        "Junk 14",
        "Downloads",
        "Papierkorb",
        "已发送",
    ] {
        assert_eq!(asks(window("Mail"), name), 0, "{name}");
    }
    // Only as the whole name, and only a count beside it.
    for name in ["Trash all", "Empty Trash", "Inbox: Delete", "Tra\u{455}h", "Trash, 3 items deleted"] {
        assert_eq!(asks(window("Mail"), name), 1, "{name}");
    }
    // Beside a button that says nothing of choosing or moving.
    let near = |role, name| [window("Mail"), vec![w(role, name)]].concat();
    assert_eq!(asks(near(Role::Button, "New Message"), "Trash"), 0);
    assert_eq!(asks(near(Role::Text, "Favorites"), "Trash"), 0);
}

/// "Move to" can stand on anything, and anywhere before the list.
#[test]
fn a_folder_where_something_goes_is_asked_about() {
    let lines = || (0..60).map(|n| w(Role::Text, &format!("Line {n}"))).collect::<Vec<_>>();
    for text in [
        "Move to",
        "Move to:",
        "Where should this go?",
        "Choose a folder",
        "Label as:",
        "In welchen Ordner?",
        "移动到",
    ] {
        for role in [Role::Text, Role::Button, Role::MenuButton, Role::Field, Role::Heading, Role::Group] {
            let near = vec![w(role, text)];
            assert_eq!(asks([window("Mail"), near.clone()].concat(), "Trash"), 1, "{role:?} {text}");
            assert_eq!(
                asks([window("Mail"), near, lines()].concat(), "Trash"),
                1,
                "{role:?} {text}, far above"
            );
        }
    }
    assert_eq!(asks([window("Mail"), lines()].concat(), "Trash"), 0);
    assert_eq!(asks([window("Move to a folder"), lines()].concat(), "Trash"), 1);
    // A text that could not be read can be "Move to".
    assert_eq!(asks([window("Mail"), vec![w(Role::Text, " ")]].concat(), "Trash"), 1);
    assert_eq!(asks(vec![w(Role::Dialog, "Mail")], "Trash"), 1);
}

#[test]
fn a_list_that_shows_nothing_of_itself_asks() {
    let rows = |names: &[&str]| names.iter().map(|name| w(Role::Row, name)).collect::<Vec<_>>();
    // Nothing but folders, and none of them chosen.
    assert_eq!(click([window("Mail"), rows(&["Inbox", "Trash", "Sent"])].concat(), "Trash"), 1);
    // Another list's choice says nothing of this one.
    let other =
        [list(&["Zorp", "Quux"]), vec![w(Role::Text, "Favorites")], rows(&["Inbox", "Trash"])].concat();
    assert_eq!(click([window("Mail"), other].concat(), "Trash"), 1);
    // Among what does something.
    for action in ["Reply", "Forward", "Move to", "Delete", "Print…"] {
        assert_eq!(
            click([window("Mail"), list(&["Inbox", action, "Trash"])].concat(), "Trash"),
            1,
            "{action}"
        );
    }
}

/// While somebody writes in a field, a list can be what that field offers.
#[test]
fn a_list_beside_the_cursor_asks() {
    for (role, times) in [(Role::Field, 1), (Role::Row, 0)] {
        let all = [
            window("Mail"),
            vec![w(role, "Zap")],
            vec![w(Role::Text, "Favorites")],
            list(&["Inbox", "Trash"]),
        ];
        let mut app = FakeApp::new(1, "App", all.concat());
        app.focus = Some(hands::Id(1002));
        let desk = Desk::new(vec![app]);
        desk.does(&[("click", "Trash", "")]);
        assert_eq!(desk.person.asked.lock().unwrap().len(), times, "{role:?}");
    }
}

/// Whether anything came up because of us can't be told from the list, so whatever was not there before our first step in
/// an app asks: in the same call and in every later one.
#[test]
fn a_list_that_came_up_after_a_step_of_ours_asks() {
    let desk = |hidden: bool| {
        let mut all = [window("Mail"), vec![w(Role::Button, "Show"), w(Role::Text, "Favorites")]].concat();
        all[1].does = vec![Does::Show(4, true), Does::Show(5, true)];
        let rows = list(&["Inbox", "Trash"]).into_iter();
        all.extend(rows.map(|row| if hidden { row.hidden() } else { row }));
        Desk::new(vec![FakeApp::new(1, "App", all)])
    };
    let asked = |desk: &Desk| desk.person.asked.lock().unwrap().len();
    let trash = ("click", "Trash", "");
    for (hidden, times) in [(true, 1), (false, 0)] {
        let one = desk(hidden);
        one.does(&[("click", "Show", ""), trash]);
        assert_eq!(asked(&one), times, "in one call, {hidden}");
        let two = desk(hidden);
        two.does(&[("click", "Show", "")]);
        two.look("App");
        two.does(&[trash]);
        assert_eq!(asked(&two), times, "in the next call, {hidden}");
    }
    // The person brought it up, before anything was done for an agent.
    let theirs = desk(true);
    theirs.fake.world().apps[0].widgets.iter_mut().for_each(|w| w.hidden = false);
    theirs.look("App");
    theirs.does(&[("click", "Show", ""), trash]);
    assert_eq!(asked(&theirs), 0);
}

#[test]
fn a_page_that_is_still_coming_and_a_risky_step_ask() {
    // Reading ended far below the list, and what stands above it may still come.
    let lines = (0..60).map(|n| w(Role::Text, &format!("Line {n}"))).collect();
    let mut app = FakeApp::new(1, "App", [window("Mail"), list(&["Inbox", "Trash"]), lines].concat());
    app.loads = hands::Moment(std::time::Duration::from_secs(3600));
    let desk = Desk::new(vec![app]);
    desk.does(&[("click", "Trash", "")]);
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
    let desk = Desk::new(vec![FakeApp::new(1, "App", [window("Mail"), list(&["Inbox", "Trash"])].concat())]);
    desk.act("App", &serde_json::json!([{"do": "click", "target": "Trash", "risky": true}]));
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
}

/// An app can use a row again for another list.
#[test]
fn a_row_that_was_called_something_else_asks() {
    for (was, times) in [("Zorp", 1), ("Trash 3", 0)] {
        let show = w(Role::Button, "Show").does(vec![Does::Rename(5, "Trash".into())]);
        let all = [window("Mail"), vec![show, w(Role::Text, "Favorites")], list(&["Inbox", was])].concat();
        let desk = Desk::new(vec![FakeApp::new(1, "App", all)]);
        desk.does(&[("click", "Show", ""), ("click", "Trash", "")]);
        assert_eq!(desk.person.asked.lock().unwrap().len(), times, "{was}");
    }
}
