//! What is chosen in a page's dialog is asked about once, by the button that commits it, and never lost on the way.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::form::{PAGE, Step, on};
use common::{Desk, SITE, allows, known};
use engine::risk::Risk;
use engine::rules::Answer;
use engine::rules::{Caller, Rule, What, Where};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role, Site, Tick};

const CREATE: Step = ("click", "Create", "");
const PHONE: Step = ("click", "Phone", "");

fn off(mut c: Widget) -> Widget {
    (c.control.tick, c.knows.tick) = (Some(Tick::Off), Some(Tick::Off));
    c
}

fn deep(mut c: Widget, depth: u8) -> Widget {
    c.control.depth = depth;
    c
}

/// As deep as what stands in the dialog.
fn inside_it(c: Widget) -> Widget {
    deep(c, 2)
}

/// A dialog on a page: a box, one that is on, two to choose from, a list, and what commits and refuses.
fn dialog() -> Vec<Widget> {
    let inside = [
        off(w(Role::Checkbox, "Phone")),
        on(w(Role::Checkbox, "Needs a second look")),
        off(w(Role::Radio, "Store release")),
        w(Role::Popup, "Bundle").offers(&["First", "Second"]),
        w(Role::Button, "Cancel").does(closes()),
        w(Role::Button, "Create").does(closes()),
    ];
    let mut all = vec![deep(w(Role::Dialog, "New App"), 1)];
    all.extend(inside.into_iter().map(inside_it));
    all
}

/// It is what the dialog in `page` stands at: 3 to 9.
fn closes() -> Vec<Does> {
    (3..10).map(|id| Does::Show(id, false)).collect()
}

/// A browser with a page that has these on it, the first with id 3. The site and the app were allowed, and nothing else.
fn page(widgets: Vec<Widget>) -> Desk {
    let mut all = vec![w(Role::Window, "Shop"), w(Role::Page, "Shop").at(PAGE)];
    all.extend(widgets.into_iter().map(|c| if c.control.place.is_page() { c } else { c.at(PAGE) }));
    let mut app = FakeApp::new(1, "Browser", all);
    app.app.kind = Kind::Browser;
    let mut desk = Desk::new(vec![app]);
    desk.caller = known(Caller::default());
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

fn with(more: Vec<Widget>) -> Desk {
    page([dialog(), more].concat())
}

/// What was asked in this call, each with why.
fn asked(desk: &Desk, steps: &[(&str, &str, &str)]) -> Vec<(Risk, String)> {
    desk.person.asked.lock().unwrap().clear();
    let out = desk.does(steps);
    assert!(!out.failed, "{}", out.text);
    desk.person.asked.lock().unwrap().iter().map(|q| (q.risk, q.what.clone())).collect()
}

fn once(all: &[(Risk, String)], button: &str, says: &str) {
    let [(_, what)] = all else { panic!("{all:?}") };
    assert!(what.contains(button) && what.contains(says), "{what}");
}

fn site() -> Where {
    Where::Site(Site::Host(SITE.into()))
}

/// Everything that isn't known goes, on this website.
fn careless(mut desk: Desk) -> Desk {
    desk.caller.kept.push(allows("unclear", Some(What::Unclear), site()));
    desk
}

#[test]
fn the_button_asks_and_no_choice_does() {
    for (choice, says) in [
        (PHONE, "“Phone” on"),
        (("click", "Needs a second look", ""), "“Needs a second look” off"),
        (("click", "Store release", ""), "“Store release”"),
        (("choose", "Bundle", "Second"), "“Bundle”: “Second”"),
    ] {
        let desk = with(vec![]);
        assert_eq!(asked(&desk, &[choice]), [], "{choice:?}");
        once(&asked(&desk, &[CREATE]), "Create", says);
        once(&asked(&with(vec![]), &[choice, CREATE]), "Create", says);
    }
}

/// Its kind goes along, also past somebody who lets go what isn't known.
#[test]
fn with_the_kind_of_what_was_chosen() {
    for button in ["Create", "Save", "Next", "Continue", "Done", "Invite", "Finish it"] {
        let mut all = dialog();
        all[6] = inside_it(w(Role::Button, button)).does(closes());
        if ["Invite", "Finish it"].contains(&button) {
            all.push(inside_it(w(Role::Button, "Save")));
        }
        let desk = careless(page(all));
        assert_eq!(asked(&desk, &[("click", "Store release", "")]), [], "{button}");
        let all = asked(&desk, &[("click", button, "")]);
        assert!(matches!(all[..], [(Risk::Publish | Risk::Share | Risk::Send, _)]), "{button}: {all:?}");
    }
}

/// A harmless name commits it as well, for all that a question can tell.
#[test]
fn a_known_name_that_commits_is_asked_about() {
    let mut all = dialog();
    all[6] = inside_it(w(Role::Button, "Apply"));
    let desk = page(all);
    asked(&desk, &[PHONE]);
    once(&asked(&desk, &[("click", "Apply", "")]), "Apply", "“Phone” on");
}

#[test]
fn also_in_a_later_call_and_out_of_sight() {
    let desk = with(vec![]);
    asked(&desk, &[PHONE]);
    desk.fake.world().apps[0].nth(4).unwrap().hidden = true;
    once(&asked(&desk, &[CREATE]), "Create", "out of sight now: “Phone” on");
}

#[test]
fn return_in_a_field_sends_it() {
    let mut desk = with(vec![inside_it(w(Role::Field, "Name"))]);
    desk.caller.kept.push(allows("send", Some(What::Send), site()));
    assert_eq!(asked(&desk, &[PHONE]), []);
    desk.fake.world().apps[0].nth(4).unwrap().hidden = true;
    let all = asked(&desk, &[("click", "Name", ""), ("press", "return", "")]);
    once(&all, "Return", "“Phone” on");
}

/// Cancel drops it, and the next Create has nothing of it. Neither has what comes after it was made.
#[test]
fn it_ends_with_its_dialog() {
    for button in ["Cancel", "Create"] {
        let desk = careless(with(vec![w(Role::Button, "Finish it")]));
        asked(&desk, &[PHONE, ("click", button, "")]);
        let desk = Desk { caller: known(Caller::default()), ..desk };
        let all = asked(&desk, &[("click", "Finish it", "")]);
        assert!(!all[0].1.contains("Phone"), "{button}: {all:?}");
    }
}

/// On the second page of a dialog nothing of the first is seen, and it ends with the dialog all the same.
#[test]
fn also_what_an_earlier_page_of_it_had() {
    let invite = inside_it(w(Role::Button, "Invite")).does(closes());
    let desk = with(vec![invite, w(Role::Button, "Finish it")]);
    for ends in ["Create", "Invite"] {
        asked(&desk, &[PHONE]);
        (3..10).for_each(|id| desk.fake.world().apps[0].nth(id).unwrap().hidden = id == 4);
        asked(&desk, &[("click", ends, "")]);
        let all = asked(&desk, &[("click", "Finish it", "")]);
        assert!(!all[0].1.contains("Phone"), "{ends}: {all:?}");
        (3..10).for_each(|id| desk.fake.world().apps[0].nth(id).unwrap().hidden = false);
    }
}

/// Each of these is asked about at once, as it was before.
#[test]
fn what_nothing_there_commits_is_asked_about() {
    let without = |at: usize| {
        let mut all = dialog();
        all[at].hidden = true;
        all
    };
    let mut link = dialog();
    link[6].control.role = Role::Link;
    let mut framed = dialog();
    framed[6] = framed[6].clone().at("https://other.example/");
    let mut flat = dialog();
    flat[0] = w(Role::Heading, "New App");
    let mut helps = dialog();
    helps[6] = inside_it(w(Role::Button, "Help"));
    let mut removes = dialog();
    removes[6] = inside_it(w(Role::Button, "Remove access"));
    for (why, all) in [
        ("no button", without(6)),
        ("none that refuses", without(5)),
        ("a link", link),
        ("in a frame", framed),
        ("no dialog", flat),
        ("only help", helps),
        ("a deed of its own", removes),
        ("beside it", [without(6), vec![w(Role::Button, "Save")]].concat()),
    ] {
        let all = asked(&page(all), &[PHONE]);
        once(&all, "Phone", "turn on");
        assert_eq!(all[0].0, Risk::Unclear, "{why}");
    }
}

/// What the page says anywhere counts: that it is done at once, or something it warns of.
#[test]
fn a_page_that_warns_asks_at_once() {
    for says in [
        "Changes apply immediately.",
        "Everything here is published for everyone to see.",
        "You pay $5 for each of them.",
        "All changes saved",
        "Saved",
        "Draft saved at 10:31",
        "Automatisch gespeichert",
    ] {
        let desk = with(vec![w(Role::Text, "").holds(says)]);
        once(&asked(&desk, &[PHONE]), "Phone", "turn on");
    }
    // A list of what was saved, and a button that leads there.
    let others = vec![w(Role::Text, "").holds("Saved searches"), w(Role::Button, "Saved")];
    assert_eq!(asked(&with(others), &[PHONE]), []);
}

/// A note that shows for a moment is remembered for as long as the app runs.
#[test]
fn a_page_that_kept_one_is_remembered() {
    let mut all = dialog();
    all[1] = inside_it(off(w(Role::Checkbox, "Phone"))).does(vec![Does::Show(10, true)]);
    all.push(w(Role::Text, "").holds("Saved").hidden());
    let desk = page(all);
    assert_eq!(asked(&desk, &[PHONE]), []);
    desk.fake.world().apps[0].nth(10).unwrap().hidden = true;
    once(&asked(&desk, &[("click", "Needs a second look", "")]), "second look", "turn off");
}

/// It did something itself if its dialog goes, or what would have committed it.
#[test]
fn a_choice_that_closes_its_dialog_is_remembered() {
    let goes: [Vec<Does>; 2] = [closes(), vec![Does::Show(9, false), Does::Show(10, true)]];
    for goes in goes {
        let mut all = dialog();
        all[1] = inside_it(off(w(Role::Checkbox, "Phone"))).does(goes);
        all.push(inside_it(w(Role::Button, "Add")).hidden());
        let desk = page(all);
        assert_eq!(asked(&desk, &[PHONE]), []);
        (3..10).for_each(|id| desk.fake.world().apps[0].nth(id).unwrap().hidden = false);
        once(&asked(&desk, &[("click", "Needs a second look", "")]), "second look", "turn off");
    }
}

/// A deed's own name is asked about where it stands, and so is a switch and one that says nothing.
#[test]
fn a_deed_and_a_switch_are_asked_about() {
    for one in [
        w(Role::Checkbox, "Delete the old one"),
        w(Role::Checkbox, "Make public"),
        w(Role::Checkbox, "Premium for $5"),
        w(Role::Switch, "Phone two"),
    ] {
        let name = one.control.label.clone();
        let desk = with(vec![inside_it(off(one))]);
        once(&asked(&desk, &[("click", &name, "")]), &name, "turn on");
    }
}

fn rule(answer: Answer, what: What, control: Option<&str>) -> Rule {
    Rule { answer, control: control.map(Into::into), ..allows("own", Some(what), site()) }
}

#[test]
fn a_rule_about_it_holds_where_it_is_chosen() {
    let public = ("click", "Store release", "");
    let mut desk = with(vec![]);
    desk.caller.layers[0].rules.push(rule(Answer::Never, What::Publish, None));
    let out = desk.does(&[public]);
    assert!(out.failed && out.text.contains("never"), "{}", out.text);
    let mut desk = with(vec![]);
    desk.caller.layers[0].rules.push(rule(Answer::Ask, What::Unclear, Some("Phone")));
    desk.caller.layers[0].rules.push(rule(Answer::Ask, What::Unclear, Some("Bundle")));
    assert_eq!(asked(&desk, &[("click", "Needs a second look", "")]), []);
    once(&asked(&desk, &[PHONE]), "Phone", "turn on");
}

/// No yes to the button lasts while something chosen goes along: next time it is something else.
#[test]
fn there_is_no_always_with_it() {
    let desk = with(vec![]);
    asked(&desk, &[PHONE, CREATE]);
    let asked = desk.person.asked.lock().unwrap();
    assert!(asked[0].always.is_none() && asked[0].for_job.is_none(), "{:?}", asked[0]);
}

/// The page may commit it all the same with the next button.
#[test]
fn a_choice_that_closes_its_dialog_still_counts() {
    let mut all = dialog();
    all[1] = inside_it(off(w(Role::Checkbox, "Phone"))).does(closes());
    all.push(w(Role::Button, "Finish it"));
    let desk = page(all);
    asked(&desk, &[PHONE]);
    once(&asked(&desk, &[("click", "Finish it", "")]), "Finish it", "out of sight now: turn on “Phone”");
}

/// What the agent itself calls risky it is asked about.
#[test]
fn a_mark_counts() {
    let desk = with(vec![]);
    let out = desk.act("Browser", &serde_json::json!([{"do": "click", "target": "Phone", "risky": true}]));
    assert!(!out.failed, "{}", out.text);
    assert_eq!(desk.person.asked.lock().unwrap().len(), 1);
}

/// What wasn't read could be a warning.
#[test]
fn a_page_that_was_not_read_whole_asks_at_once() {
    let desk = with(vec![]);
    desk.fake.world().apps[0].cut = true;
    once(&asked(&desk, &[PHONE]), "Phone", "turn on");
}
