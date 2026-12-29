//! What waits for its button isn't lost on the way there: by a stop, by a page that goes and comes back or changes it
//! by itself, or by a button that needs the front.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::Desk;
use common::dialog::{CREATE, PHONE, asked, closes, deep, dialog, inside_it, off, once, page, with};
use common::odd::Odd;
use engine::risk::Risk;
use engine::{Call, Engine, Limits};
use hands::fake::{Does, Fake, w};
use hands::{Action, Hands, Id, Place, Role, Trouble};
use serde_json::json;

const WAITS: &str = "until now: ";
const NOT_SAVED: &str = "no button has saved it yet, and the person wasn't asked about it.";

/// What a question names as not asked about until now, without all else that it tells.
fn open(what: &str) -> &str {
    what.split_once(WAITS).and_then(|(_, rest)| rest.split(". ").next()).unwrap_or_default()
}

/// Whether this is a click on what is called so.
fn clicks(action: &Action, name: &str) -> bool {
    matches!(action, Action::Press(c) if c.label == name)
}

/// The same desk, where this is done in place of what the app would do, if it gives anything.
fn instead(desk: Desk, act: impl Fn(&Fake, &Action) -> Option<Trouble> + Send + Sync + 'static) -> Desk {
    let act = Box::new(move |fake: &Fake, permit: engine::guard::Permit, until| {
        let action = permit.action().clone();
        if let Some(trouble) = act(fake, &action) {
            return Err(trouble);
        }
        fake.act(permit, until)
    });
    let engine = Engine::new(Arc::new(Odd { act, ..Odd::new(&desk.fake) }), Limits::default());
    Desk { engine, ..desk }
}

/// Nobody looked after the click, so nobody knows what it did.
#[test]
fn a_stop_right_after_it() {
    let stop = Arc::new(AtomicBool::new(false));
    let on_click = Arc::clone(&stop);
    let desk = instead(with(vec![]), move |_, action| {
        on_click.store(clicks(action, "Phone"), Ordering::SeqCst);
        None
    });
    let cancelled = || stop.load(Ordering::SeqCst);
    let call = Call { caller: desk.caller.clone(), person: &desk.person, cancelled: &cancelled };
    let out = desk.engine.act(&call, "Browser", &json!([{"do": "click", "target": "Phone"}]));
    assert!(out.text.contains("not seen") && out.text.contains(NOT_SAVED), "{}", out.text);
    stop.store(false, Ordering::SeqCst);
    desk.fake.pass(Duration::from_secs(1));
    once(&asked(&desk, &[CREATE]), "Create", &format!("{WAITS}“Phone” on"));
}

/// "Discard changes?", and "Keep editing" leads to a page of the dialog that doesn't show it, or shows two of the name.
#[test]
fn a_dialog_that_comes_back() {
    for twice in [false, true] {
        let mut all = dialog();
        let hides = closes().into_iter().chain([10, 11].map(|id| Does::Show(id, true))).collect();
        all[5] = inside_it(w(Role::Button, "Cancel")).does(hides);
        let back = [3, 8, 9].map(|id| Does::Show(id, true)).into_iter();
        let twins = twice.then(|| [4, 12].map(|id| Does::Show(id, true))).into_iter().flatten();
        let hides = [10, 11].map(|id| Does::Show(id, false));
        all.push(deep(w(Role::Dialog, "Discard changes?"), 1).hidden());
        all.push(
            inside_it(w(Role::Button, "Keep editing"))
                .hidden()
                .does(back.chain(twins).chain(hides).collect()),
        );
        let desk = page(all);
        // Drawn anew, so that only what it is called tells that it is the same.
        asked(&desk, &[PHONE]);
        asked(&desk, &[("click", "Cancel", ""), ("click", "Keep editing", "")]);
        once(&asked(&desk, &[CREATE]), "Create", &format!("{WAITS}“Phone” on"));
    }
}

/// A page can draw its dialog anew. It goes with that one then, and doesn't go as long as that one is there.
#[test]
fn a_dialog_that_is_drawn_anew() {
    let redrawn = |fake: &Fake| {
        fake.world().apps[0].nth(3).into_iter().for_each(|d| d.control.id = Id(1050));
    };
    let mut all = dialog();
    let goes = (4..10).chain([50]).map(|id| Does::Show(id, false)).collect();
    all[5] = inside_it(w(Role::Button, "Cancel")).does(goes);
    all.push(w(Role::Button, "Finish it"));
    let desk = page(all);
    asked(&desk, &[PHONE]);
    // On a page of it that doesn't show what was chosen.
    desk.fake.world().apps[0].nth(4).unwrap().hidden = true;
    redrawn(&desk.fake);
    asked(&desk, &[("click", "Cancel", "")]);
    let all = asked(&desk, &[("click", "Finish it", "")]);
    assert!(all.iter().all(|(_, what)| open(what).is_empty()), "{all:?}");

    let mut all = dialog();
    all[6] = inside_it(w(Role::Button, "Create"));
    let desk = instead(page(all), move |fake, action| {
        clicks(action, "Create").then(|| redrawn(fake));
        None
    });
    let release = ("click", "Store release", "");
    let all = asked(&desk, &[release, CREATE, CREATE]);
    let risks: Vec<_> = all.iter().map(|(risk, _)| *risk).collect();
    assert_eq!(risks, [Risk::Publish, Risk::Publish], "{all:?}");
}

/// What wasn't done chose nothing, by all that the receipt says. What came out otherwise did.
#[test]
fn a_choice_that_failed() {
    let desk = instead(with(vec![]), |_, action| clicks(action, "Phone").then_some(Trouble::Disabled));
    let out = desk.does(&[PHONE]);
    assert!(out.failed && !out.text.contains("It is only chosen"), "{}", out.text);
    let mut all = dialog();
    all[1] = all[1].clone().does(vec![Does::Flip(4)]);
    let out = page(all).does(&[PHONE]);
    assert!(out.text.contains("It was done, and") && out.text.contains(NOT_SAVED), "{}", out.text);
}

/// Only what refuses ends it, whatever else takes the dialog away.
#[test]
fn a_dialog_that_goes_by_another_way() {
    let ways = [
        (w(Role::Button, "Fold it up"), ("click", "Fold it up", "")),
        (w(Role::Field, "Name"), ("type", "Name", "Ana")),
        (w(Role::Checkbox, "Compact"), ("click", "Compact", "")),
    ];
    for (one, step) in ways {
        let mut all = dialog();
        all.push(inside_it(one).does(closes()));
        all.push(w(Role::Button, "Finish it"));
        let desk = page(all);
        desk.person.yes.store(true, Ordering::SeqCst);
        asked(&desk, &[PHONE]);
        // Either is the one that names it.
        let mut all = asked(&desk, &[step]);
        all.extend(asked(&desk, &[("click", "Finish it", "")]));
        assert!(all.iter().any(|(_, what)| what.contains("“Phone”")), "{step:?}: {all:?}");
    }
}

/// Another choice has the page take it away, and then bring it back.
#[test]
fn one_that_the_page_turns() {
    let mut all = dialog();
    all.push(inside_it(off(w(Role::Checkbox, "Tablet"))).does(vec![Does::Flip(4)]));
    let desk = page(all);
    let tablet = ("click", "Tablet", "");
    asked(&desk, &[PHONE, tablet]);
    asked(&desk, &[tablet]);
    let all = asked(&desk, &[CREATE]);
    let named = open(&all[0].1);
    assert!(all.len() == 1 && named.contains("“Phone” on"), "{all:?}");
}

/// The same for a list that says more than was picked.
#[test]
fn a_list_that_says_it_otherwise() {
    let mut all = dialog();
    let says = Does::Say(7, "Second, for 2 people".into());
    all.push(inside_it(off(w(Role::Checkbox, "Tablet"))).does(vec![says]));
    let desk = page(all);
    asked(&desk, &[("choose", "Bundle", "Second")]);
    asked(&desk, &[("click", "Tablet", "")]);
    let all = asked(&desk, &[CREATE]);
    let named = open(&all[0].1);
    assert!(named.contains("Second, for 2 people"), "{all:?}");
}

/// A double click chooses a row and can be the end of its dialog, and a tab can be called like the button.
#[test]
fn what_commits_is_no_button() {
    for (role, name, verb) in [(Role::Row, "Lunch", "open"), (Role::Tab, "Save", "click")] {
        let desk = with(vec![inside_it(w(role, name)).does(closes())]);
        asked(&desk, &[PHONE]);
        let all = asked(&desk, &[(verb, name, "")]);
        once(&all, name, &format!("{WAITS}“Phone” on"));
    }
}

/// The same for whatever else a page has to choose from, by a double click and by Return. A click only chooses.
#[test]
fn a_double_click_or_return_on_a_choice_can_be_the_end() {
    for role in [Role::Option, Role::Row, Role::Radio] {
        for step in [("open", "Lunch", ""), ("press", "return", ""), ("click", "Lunch", "")] {
            let desk = with(vec![inside_it(w(role, "Lunch")).does(closes())]);
            asked(&desk, &[PHONE]);
            let id = desk.fake.world().apps[0].nth(10).unwrap().control.id;
            desk.fake.world().apps[0].focus = Some(id);
            let all = asked(&desk, &[step]);
            let named = all.iter().any(|(_, what)| open(what).contains("“Phone” on"));
            assert_eq!(named, step.0 != "click", "{role:?} {step:?}: {all:?}");
        }
    }
}

/// One that is asked about at once is only chosen by a click, and commits nothing beside it.
#[test]
fn a_click_on_a_choice_names_only_that() {
    for role in [Role::Option, Role::Row, Role::Radio] {
        let desk = with(vec![inside_it(w(role, "Make public"))]);
        asked(&desk, &[PHONE]);
        let all = asked(&desk, &[("click", "Make public", "")]);
        assert!(all.len() == 1 && open(&all[0].1).is_empty(), "{role:?}: {all:?}");
    }
}

/// An option can be told as one of the list that it hangs from.
#[test]
fn a_double_click_on_an_option_of_a_list_can_be_the_end() {
    let desk = with(vec![inside_it(w(Role::Option, "Lunch")).does(closes())]);
    let list = desk.fake.world().apps[0].nth(7).unwrap().control.id;
    desk.fake.world().apps[0].nth(10).unwrap().control.of = Some(list);
    asked(&desk, &[PHONE]);
    once(&asked(&desk, &[("open", "Lunch", "")]), "Lunch", &format!("{WAITS}“Phone” on"));
}

/// It is judged once more in front, by the same yes.
#[test]
fn a_button_that_needs_the_front_is_asked_about_once() {
    let mut all = dialog();
    all[6].shy = true;
    let desk = page(all);
    asked(&desk, &[PHONE]);
    once(&asked(&desk, &[CREATE]), "Create", &format!("{WAITS}“Phone” on"));
    assert!(desk.person.asked.lock().unwrap().iter().all(|q| !q.what.starts_with(common::ONCE_MORE)));
    let desk = with(vec![inside_it(w(Role::Field, "Name"))]);
    asked(&desk, &[PHONE]);
    let all = asked(&desk, &[("front", "", ""), ("click", "Name", ""), ("press", "return", "")]);
    let sends: Vec<_> = all.iter().filter(|(_, what)| what.contains("Return")).collect();
    assert!(sends.len() == 1 && sends[0].1.contains("“Phone” on"), "{all:?}");
}

/// Nobody was asked about it by a button that was never pressed.
#[test]
fn a_button_that_fails_settles_nothing() {
    let desk = instead(with(vec![]), |_, action| clicks(action, "Create").then_some(Trouble::Gone));
    asked(&desk, &[PHONE]);
    for _ in 0..2 {
        desk.person.asked.lock().unwrap().clear();
        assert!(desk.does(&[CREATE]).failed);
        let all = desk.person.asked.lock().unwrap();
        assert!(all[0].what.contains(&format!("{WAITS}“Phone” on")), "{all:?}");
    }
}

/// The dialog warned as it was asked about, and no longer does once the app is in front.
#[test]
fn one_that_waits_only_by_the_last_look() {
    let warns = inside_it(w(Role::Text, "").holds("This deletes what was there before."));
    for first in [true, false] {
        let mut desk = with(vec![warns.clone()]);
        desk.fake.world().apps[0].nth(4).unwrap().shy = true;
        desk = instead(desk, move |fake, action| {
            if first && clicks(action, "Phone") || matches!(action, Action::Front) {
                fake.world().by_itself(1, Duration::ZERO, Does::Show(10, false));
            }
            None
        });
        once(&asked(&desk, &[PHONE]), "Phone", "turn on");
        once(&asked(&desk, &[CREATE]), "Create", &format!("{WAITS}“Phone” on"));
    }
}

/// It can be the page that the button is on.
#[test]
fn a_page_that_cannot_be_told() {
    for at_first in [true, false] {
        let desk = with(vec![]);
        let set = |address: &str| {
            for widget in desk.fake.world().apps[0].widgets.iter_mut().skip(1) {
                widget.control.place = Place::page(address, None);
            }
        };
        set(if at_first { "" } else { "https://example.com/" });
        let _ = asked(&desk, &[PHONE]);
        set(if at_first { "https://example.com/" } else { "" });
        desk.fake.world().apps[0].nth(4).unwrap().hidden = true;
        let all = asked(&desk, &[CREATE]);
        let creates = all.iter().find(|(_, what)| what.contains("click “Create”"));
        assert!(creates.is_some_and(|(_, what)| what.contains(WAITS) && what.contains("“Phone”")), "{all:?}");
    }
}

/// Once it was asked about and made, another dialog without a name is another form.
#[test]
fn a_dialog_without_a_name_is_not_every_other() {
    let mut all = dialog();
    all[0].control.label.clear();
    all[6] = inside_it(w(Role::Button, "Create")).does(closes());
    all.push(deep(w(Role::Dialog, ""), 1).hidden());
    all.push(inside_it(w(Role::Button, "Finish it")).hidden());
    let desk = page(all);
    asked(&desk, &[("click", "Store release", ""), CREATE]);
    [10, 11].iter().for_each(|id| desk.fake.world().apps[0].nth(*id).unwrap().hidden = false);
    let all = asked(&desk, &[("click", "Finish it", "")]);
    assert!(all.len() == 1 && !all[0].1.contains("Store release"), "{all:?}");
}
