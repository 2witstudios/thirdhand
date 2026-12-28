//! "Save" on a page keeps something for others. Whoever lets go what isn't known is still asked about that.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::dialog::{asked, closes, dialog, inside_it, off, once, page, site};
use common::{Desk, allows, known};
use engine::risk::Risk;
use engine::rules::{Answer, Caller, Level, Rule, What};
use hands::fake::{Does, Widget, w};
use hands::{Kind, Role};

const SAVE: (&str, &str, &str) = ("click", "Save", "");
const FAR: &str = "Changes on this page are published immediately";

fn may(mut desk: Desk, whats: &[What]) -> Desk {
    desk.caller = known(Caller::default());
    desk.caller.kept.extend(whats.iter().map(|what| allows("yes", Some(*what), site())));
    desk
}

/// A form without a dialog: a field, a button, and far below it what the page says.
fn form(button: &str, says: &[&str]) -> Vec<Widget> {
    let mut all =
        vec![w(Role::Field, "Subtitle"), w(Role::Button, button).does(vec![Does::Record("done".into())])];
    all.extend((0..30).map(|n| w(Role::Link, &format!("Part {n}"))));
    all.extend(says.iter().map(|text| w(Role::Text, text)));
    all
}

/// The dialog with this button in place of its own.
fn commits(button: &str) -> Vec<Widget> {
    let mut all = dialog();
    all[6] = inside_it(w(Role::Button, button)).does(closes());
    all
}

fn risks(desk: &Desk, steps: &[(&str, &str, &str)]) -> Vec<Risk> {
    asked(desk, steps).iter().map(|(risk, _)| *risk).collect()
}

fn rule(answer: Answer, what: Option<What>, control: Option<&str>) -> Rule {
    Rule { id: "own".into(), answer, control: control.map(str::to_owned), ..allows("", what, site()) }
}

#[test]
fn it_is_asked_about_whoever_lets_go_what_is_not_known() {
    for name in
        ["Save", "Save changes", "Save draft", "Änderungen speichern", "保存", "Enregistrer", "Create", "Add"]
    {
        let step = [("click", name, "")];
        for (page_of, all) in [("page", form(name, &[])), ("dialog", commits(name))] {
            assert_eq!(
                risks(&may(page(all.clone()), &[What::Unclear]), &step),
                [Risk::Keep],
                "{name}, {page_of}"
            );
            assert_eq!(risks(&may(page(all), &[What::Unclear, What::Keep]), &step), [], "{name}, {page_of}");
        }
    }
    // Nothing else is any different.
    let desk = may(page(form("Finish it", &[])), &[What::Unclear]);
    assert_eq!(risks(&desk, &[("click", "Finish it", "")]), []);
}

/// Making something can do more than keep it.
#[test]
fn only_the_name_save_is_known_to_do_no_more() {
    for (name, asks) in [("Save", 0), ("Create", 1), ("Add", 1), ("Enregistrer", 1)] {
        let desk = may(page(form(name, &[])), &[What::Keep]);
        assert_eq!(risks(&desk, &[("click", name, "")]).len(), asks, "{name}");
    }
    // One that is no button, or says more than its name.
    let mut row = form("Save", &[]);
    row[1].control.role = Role::MenuItem;
    let mut more = form("Save", &[]);
    more[1].control.value = "for the whole team".into();
    for (why, all) in [("an item", row), ("more", more)] {
        assert_eq!(risks(&may(page(all), &[What::Keep]), &[SAVE]).len(), 1, "{why}");
    }
}

#[test]
fn what_the_page_says_far_off_still_counts() {
    let desk = may(page(form("Save", &[FAR])), &[What::Keep, What::Unclear]);
    assert_eq!(risks(&desk, &[SAVE]), [Risk::Publish]);
}

/// The worst of it comes first in the question.
#[test]
fn keeping_is_told_last() {
    let mut all = commits("Save");
    all[3].control.label = "Public".into();
    let desk = may(page(all), &[]);
    assert_eq!(risks(&desk, &[("click", "Public", "")]), [Risk::Publish]);
    desk.fake.world().apps[0].nth(6).unwrap().hidden = true;
    assert_eq!(risks(&desk, &[SAVE]), [Risk::Publish]);
}

/// What was chosen counts for it as well, however it is committed and also in a later call.
#[test]
fn so_does_what_was_chosen() {
    let public = || {
        let mut all = commits("Save");
        all[3].control.label = "Public".into();
        all.push(inside_it(w(Role::Field, "Name")));
        may(page(all), &[What::Keep, What::Send])
    };
    for ways in [vec![SAVE], vec![("click", "Name", ""), ("press", "return", "")]] {
        for away in [false, true] {
            let desk = public();
            assert_eq!(risks(&desk, &[("click", "Public", "")]).len(), 1);
            desk.fake.world().apps[0].nth(6).unwrap().hidden = away;
            let all = asked(&desk, &ways);
            assert!(matches!(&all[..], [(_, what)] if what.contains("Public")), "{ways:?}, {away}: {all:?}");
        }
    }
}

/// What was chosen goes along, however it is committed.
#[test]
fn what_waited_is_asked_about_with_it() {
    let public = ("click", "Store release", "");
    for button in ["Save", "Next"] {
        let desk = may(page(commits(button)), &[What::Keep]);
        let steps = [public, ("click", button, "")];
        assert_eq!(risks(&desk, &steps), [Risk::Publish], "{button}");
    }
    // Turned off as well.
    let desk = may(page(commits("Save")), &[What::Keep]);
    once(&asked(&desk, &[("click", "Needs a second look", ""), SAVE]), "Save", "“Needs a second look” off");
    // With Return, and with what an earlier call chose and nobody sees any more.
    let mut all = commits("Save");
    all.push(inside_it(w(Role::Field, "Name")));
    let desk = may(page(all), &[What::Keep, What::Send]);
    assert_eq!(risks(&desk, &[public]), []);
    desk.fake.world().apps[0].nth(6).unwrap().hidden = true;
    let sent = asked(&desk, &[("click", "Name", ""), ("press", "return", "")]);
    assert!(matches!(&sent[..], [(_, what)] if what.contains("Store release")), "{sent:?}");
    let desk = may(page(commits("Save")), &[What::Keep]);
    assert_eq!(risks(&desk, &[public]), []);
    desk.fake.world().apps[0].nth(6).unwrap().hidden = true;
    assert_eq!(risks(&desk, &[SAVE]), [Risk::Publish]);
}

/// A "Save" that isn't the form's own doesn't make a choice wait.
#[test]
fn another_save_commits_nothing_of_the_form() {
    let phone = ("click", "Phone", "");
    let beside = |other: Widget| {
        let mut all = dialog();
        all[6].hidden = true;
        all.push(other);
        may(page(all), &[What::Keep])
    };
    let outside = beside(w(Role::Button, "Save"));
    let framed = beside(inside_it(w(Role::Button, "Save")).at("https://other.example/"));
    for (why, desk) in [("outside", outside), ("in a frame", framed)] {
        assert_eq!(risks(&desk, &[phone]), [Risk::Unclear], "{why}");
    }
}

/// Until a rule speaks of keeping, what was said of what isn't known holds for it, but for a yes.
#[test]
fn a_rule_from_before_still_holds() {
    let at_full = |rules: Vec<Rule>| {
        let mut desk = page(form("Save", &[]));
        desk.caller.layers[0].level = Level::Full;
        desk.caller.layers[0].rules = rules;
        let out = desk.does(&[SAVE]);
        (out.failed, desk.person.asked.lock().unwrap().len())
    };
    let (unclear, keep) = (Some(What::Unclear), Some(What::Keep));
    let (went, asks, stopped) = ((false, 0), (false, 1), (true, 0));
    assert_eq!(at_full(vec![]), went);
    assert_eq!(at_full(vec![rule(Answer::Never, unclear, None)]), stopped);
    assert_eq!(at_full(vec![rule(Answer::Ask, unclear, None)]), asks);
    assert_eq!(at_full(vec![rule(Answer::Never, unclear, None), rule(Answer::Allow, keep, None)]), went);
    assert_eq!(at_full(vec![rule(Answer::Never, unclear, None), rule(Answer::Ask, keep, None)]), asks);
    // One that has ended lifts nothing.
    let ended = Rule { until: Some(0), ..rule(Answer::Allow, keep, None) };
    assert_eq!(at_full(vec![rule(Answer::Never, unclear, None), ended]), stopped);
    // One about this very button isn't lifted by one about all of them.
    let button = rule(Answer::Never, unclear, Some("Save"));
    assert_eq!(at_full(vec![button, rule(Answer::Allow, keep, None)]), stopped);
}

/// Return in a page with many buttons is one on any of them, and nobody goes through each.
#[test]
fn also_among_many_buttons() {
    let mut all = commits("Save");
    all.push(inside_it(w(Role::Field, "Name")));
    all.extend((0..13).map(|n| w(Role::Button, &format!("Part {n}"))));
    let steps = [("click", "Name", ""), ("press", "return", "")];
    let asks = |all: Vec<Widget>| risks(&may(page(all), &[What::Send, What::Unclear]), &steps).len();
    assert_eq!(asks(all.clone()), 1);
    all[6].control.label = "Finish it".into();
    assert_eq!(asks(all), 0);
}

/// Whichever way it is used, and whatever the page calls it.
#[test]
fn a_double_click_is_the_same() {
    for role in [Role::Image, Role::Row, Role::Button] {
        for step in [("open", "Save", ""), SAVE] {
            let mut all = form("Save", &[]);
            all[1].control.role = role;
            let desk = may(page(all), &[What::Unclear]);
            assert_eq!(risks(&desk, &[step]), [Risk::Keep], "{role:?} {step:?}");
        }
    }
}

/// The key that saves goes to the page as well, whether its button is there or not.
#[test]
fn the_key_and_the_menu_are_the_same() {
    for shown in [true, false] {
        let mut all = form("Save", &[]);
        all[1].hidden = !shown;
        let desk = may(page(all), &[What::Unclear]);
        desk.fake.world().apps[0].app.kind = Kind::Browser;
        let all = asked(&desk, &[("click", "Subtitle", ""), ("press", "cmd+s", "")]);
        assert!(matches!(all[..], [(Risk::Keep, _)]), "{shown}: {all:?}");
    }
}

/// An app's own Save keeps the open document, and is nobody else's.
#[test]
fn only_on_a_page() {
    let field = off(w(Role::Checkbox, "Phone"));
    let mut app = hands::fake::FakeApp::new(
        1,
        "Editor",
        vec![w(Role::Window, "Letter"), field, w(Role::Button, "Create")],
    );
    app.app.kind = Kind::Ordinary;
    let mut desk = Desk::new(vec![app]);
    desk.caller = common::may("test.editor", &[What::Unclear]);
    let out = desk.does(&[("click", "Create", "")]);
    assert!(!out.failed, "{}", out.text);
    assert_eq!(desk.person.asked.lock().unwrap().len(), 0);
}

/// "Always" is for just this Save, and for a job for this one with whatever is filled in.
#[test]
fn it_can_be_said_for_longer() {
    let mut desk = page(form("Save", &[]));
    desk.caller.job = Some("job".into());
    asked(&desk, &[SAVE]);
    let first = desk.person.asked.lock().unwrap()[0].clone();
    assert_eq!(first.for_job.as_ref().and_then(|r| r.what), Some(What::Keep));
    assert_eq!(first.always.as_ref().and_then(|r| r.what), Some(What::Keep));
    assert_eq!(first.always.unwrap().control.as_deref(), Some("Save"));
    let all = asked(&page(form("Create", &[])), &[("click", "Create", "")]);
    assert!(
        all[0].1.contains("Nothing says what else it does") && !first.what.contains("what else"),
        "{all:?}"
    );
}
