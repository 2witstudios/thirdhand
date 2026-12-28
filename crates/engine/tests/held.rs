//! What an agent chose in a form counts for whatever commits it, by its kind: "Public", and then an ordinary "Save".
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::Ordering;

use common::{Desk, SITE, allows, known};
use engine::risk::Risk;
use engine::rules::{Caller, What, Where};
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Kind, Role, Site};

type Step = (&'static str, &'static str, &'static str);

const PUBLIC: Step = ("click", "Public", "");
const PRIVATE: Step = ("click", "Private", "");
const SAVE: Step = ("click", "Save", "");

/// Nothing on it says that "Save" publishes.
fn page(more: Vec<Widget>) -> Vec<Widget> {
    let record = |what: &str| vec![Does::Record(what.into())];
    let mut all = vec![
        w(Role::Window, "Shop"),
        w(Role::Page, "Product page"),
        w(Role::Heading, "Product page"),
        w(Role::Text, "").holds("Visibility"),
        w(Role::Radio, "Private"),
        w(Role::Radio, "Public"),
        w(Role::Checkbox, "Publish automatically"),
        w(Role::Field, "Material"),
        w(Role::Button, "Save").does(record("saved")),
        w(Role::Button, "Next").does(record("next")),
        w(Role::Button, "Refresh").does(record("refreshed")),
        w(Role::Button, "Cancel").does(record("cancelled")),
    ];
    all.extend(more);
    all
}

/// A shop in a browser, where the person lets everything go that isn't known.
fn shop(more: Vec<Widget>) -> Desk {
    let widgets = page(more).into_iter().enumerate();
    let on_page = |(i, w): (usize, Widget)| if i == 0 { w } else { w.at("https://example.com/") };
    let mut app = FakeApp::new(1, "Browser", widgets.map(on_page).collect());
    app.app.kind = Kind::Browser;
    desk(app)
}

fn desk(mut app: FakeApp) -> Desk {
    use hands::Tick::{Off, On};
    for (id, tick) in [(5, On), (6, Off), (7, On)] {
        let one = app.nth(id).unwrap();
        (one.control.tick, one.knows.tick) = (Some(tick), Some(tick));
    }
    let mut desk = Desk::new(vec![app]);
    let mut caller = known(Caller::default());
    let site = Where::Site(Site::Host(SITE.into()));
    caller.kept.extend([site, Where::AnyApp].map(|place| allows("unclear", Some(What::Unclear), place)));
    desk.caller = caller;
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

/// What was asked in this call, each with why.
fn asked(desk: &Desk, steps: &[Step]) -> Vec<(Risk, String)> {
    desk.person.asked.lock().unwrap().clear();
    let out = desk.does(steps);
    assert!(!out.failed, "{}", out.text);
    let all = desk.person.asked.lock().unwrap();
    all.iter().map(|q| (q.risk, q.what.clone())).collect()
}

fn publishes(all: &[(Risk, String)], says: &str) {
    let [(Risk::Publish, what)] = all else { panic!("{all:?}") };
    assert!(what.contains(says), "{what}");
}

#[test]
fn whatever_commits_it_publishes_too() {
    for commits in [SAVE, ("click", "Next", "")] {
        let desk = shop(vec![]);
        publishes(&asked(&desk, &[PUBLIC]), "Public");
        publishes(&asked(&desk, &[commits]), "Public");
        assert_eq!(asked(&shop(vec![]), &[PUBLIC, commits]).len(), 2, "{commits:?}");
    }
}

/// Return in a field sends the form. Somebody who lets that go is asked once it publishes.
#[test]
fn so_does_return() {
    let steps = [("click", "Material", ""), ("press", "return", "")];
    for (first, asks) in [(vec![], 0), (vec![PUBLIC], 1)] {
        let mut desk = shop(vec![]);
        desk.caller.kept.push(allows("send", Some(What::Send), Where::Site(Site::Host(SITE.into()))));
        let _ = desk.does(&first);
        // What is seen there counts for Return anyway.
        desk.fake.world().apps[0].widgets[5..7].iter_mut().for_each(|w| w.hidden = true);
        assert_eq!(asked(&desk, &steps).len(), asks, "{first:?}");
    }
}

/// Then the question says what was chosen, since nobody sees it.
#[test]
fn also_when_it_is_out_of_sight() {
    let desk = shop(vec![]);
    asked(&desk, &[PUBLIC]);
    desk.fake.world().apps[0].widgets[5].hidden = true;
    publishes(&asked(&desk, &[SAVE]), "Filled in before and out of sight now: “Public”");
}

/// Off is a choice like on, and the question says which.
#[test]
fn turned_off_counts_too() {
    let desk = shop(vec![]);
    asked(&desk, &[("click", "Publish automatically", "")]);
    desk.fake.world().apps[0].widgets[6].hidden = true;
    publishes(&asked(&desk, &[SAVE]), "turn off “Publish automatically”");
}

/// "On" says nothing. What stands above it does.
#[test]
fn what_it_is_about_counts() {
    let more = vec![w(Role::Text, "").holds("Publish without review"), w(Role::Radio, "On")];
    let desk = shop(more);
    let _ = desk.does(&[("click", "On", "")]);
    desk.fake.world().apps[0].widgets[12..14].iter_mut().for_each(|w| w.hidden = true);
    publishes(&asked(&desk, &[SAVE]), "out of sight now: “On”");
}

/// What the agent took back again is no choice of its own any more.
#[test]
fn not_when_it_was_taken_back() {
    let desk = shop(vec![]);
    asked(&desk, &[PUBLIC, PRIVATE]);
    assert_eq!(asked(&desk, &[SAVE]), []);
}

#[test]
fn what_commits_nothing_is_not_asked_about() {
    let desk = shop(vec![]);
    asked(&desk, &[PUBLIC]);
    assert_eq!(asked(&desk, &[("click", "Refresh", ""), ("click", "Cancel", "")]), []);
    let untouched = shop(vec![]);
    assert_eq!(asked(&untouched, &[SAVE]), []);
}

/// A yes to this Save is none to the next one, with something else chosen.
#[test]
fn no_yes_to_it_lasts() {
    let desk = shop(vec![]);
    asked(&desk, &[PUBLIC]);
    asked(&desk, &[SAVE]);
    let asked = desk.person.asked.lock().unwrap();
    assert!(asked[0].always.is_none() && asked[0].for_job.is_none(), "{:?}", asked[0]);
}

/// Something else that is agreed to on the way commits nothing of it.
#[test]
fn a_dialog_on_the_way_ends_nothing() {
    let more = vec![
        w(Role::Dialog, "Cookies"),
        w(Role::Button, "Accept").does(vec![Does::Show(13, false), Does::Show(14, false)]),
    ];
    let desk = shop(more);
    asked(&desk, &[PUBLIC]);
    desk.fake.world().apps[0].widgets[5].hidden = true;
    let accept = desk.does(&[("click", "Accept", "")]);
    assert!(!accept.text.contains("Cookies") && !accept.failed, "{}", accept.text);
    publishes(&asked(&desk, &[SAVE]), "Public");
}

/// Once the form is gone with its button, the next one is another.
#[test]
fn it_ends_with_the_form_it_was_in() {
    let desk = shop(vec![]);
    let gone = (5..=13).map(|id| Does::Show(id, false)).collect::<Vec<_>>();
    let other = [Does::Show(13, true)];
    desk.fake.world().apps[0].widgets[8].control.label = "Save".into();
    desk.fake.world().apps[0].widgets[8].does = gone.into_iter().chain(other).collect();
    let _ = &desk;
    asked(&desk, &[PUBLIC]);
    asked(&desk, &[SAVE]);
    desk.fake.world().apps[0].widgets[9].hidden = false;
    assert_eq!(asked(&desk, &[("click", "Next", "")]), []);
}

/// In an app's own window "Save" is known to only save, unless something was chosen for it.
#[test]
fn an_app_of_its_own_is_no_other() {
    let desk = desk(FakeApp::new(1, "Shop", page(vec![])));
    publishes(&asked(&desk, &[PUBLIC]), "Public");
    // With nothing beside it that is set, the button is known.
    desk.fake.world().apps[0].widgets[4..8].iter_mut().for_each(|w| w.hidden = true);
    publishes(&asked(&desk, &[SAVE]), "Public");
}
