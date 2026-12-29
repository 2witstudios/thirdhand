//! A list of options that was opened and whose options are loading still, so that nothing tells that it is open. It would take
//! the person's next key. And what only calls itself such a list, in a page: a menu, a panel.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use common::{Desk, odd::Odd};
use engine::guard::Permit;
use engine::rules::{Caller, Level};
use engine::{Engine, Limits};
use hands::fake::{Does, Fake, FakeApp, Manner, Twist, Widget, w};
use hands::{Action, Answer, Hands, Id, Kind, Moment, Role, Trouble};

const MAY: &str = "Its list of options may still be open.";

fn form(widgets: Vec<Widget>) -> Desk {
    let mut desk =
        Desk::new(vec![FakeApp::new(1, "Form", [vec![w(Role::Window, "Form")], widgets].concat())]);
    desk.caller = common::known(Caller::at(Level::Full));
    desk
}

fn plans(options: &[&str]) -> Desk {
    let plan = w(Role::Popup, "Plan").offers(options);
    form(vec![plan, w(Role::Text, "Ready"), w(Role::Button, "Go")])
}

/// The same with a list that says "Loading…" once it is open.
fn slow() -> Desk {
    let desk = plans(&["Free", "Team"]);
    desk.fake.world().apps[0].widgets[1].empty = true;
    desk
}

/// The same desktop, where what is done goes this way.
fn through(
    desk: Desk,
    act: impl Fn(&Fake, Permit, Moment) -> Result<Answer, Trouble> + Send + Sync + 'static,
) -> Desk {
    let hands = Odd { act: Box::new(act), ..Odd::new(&desk.fake) };
    Desk { engine: Engine::new(Arc::new(hands), Limits::default()), ..desk }
}

/// It says of what it opens only that it was asked without a mistake.
fn only_asked(desk: Desk) -> Desk {
    through(desk, |fake, permit, until| {
        let unfolds = matches!(permit.action(), Action::Unfold(_));
        fake.act(permit, until).map(|answer| if unfolds { Answer::Shown } else { answer })
    })
}

fn folds(desk: &Desk) -> Vec<Id> {
    let world = desk.fake.world();
    let shut = |a: &Action| if let Action::Fold(c) = a { Some(c.id) } else { None };
    world.journal.iter().filter_map(|e| shut(&e.action)).collect()
}

/// Its options are loading still when the click has been answered for. Until they are there nothing tells that it is open,
/// and it would take the person's next key.
#[test]
fn a_list_whose_options_load_for_long_is_closed_as_well() {
    for steps in [&[("click", "Plan", "")][..], &[("click", "Plan", ""), ("wait", "Ready", "1")]] {
        let desk = slow();
        let text = desk.does(steps).text;
        assert!(!desk.fake.world().apps[0].widgets[1].open && !text.contains("list of options"), "{text}");
    }
    // Before a key is pressed that it would take.
    let desk = slow();
    let _ = desk.does(&[("click", "Plan", ""), ("press", "f5", "")]);
    let world = desk.fake.world();
    let at = |what: fn(&Action) -> bool| world.journal.iter().position(|e| what(&e.action));
    let (shut, key) = (at(|a| matches!(a, Action::Fold(_))), at(|a| matches!(a, Action::Keys(..))));
    assert!(shut.is_some() && key.is_some() && shut < key, "{:?}", world.journal);
    // A wait for one of them leaves it as it is.
    let desk = slow();
    let out = desk.does(&[("click", "Plan", ""), ("wait", "Team", "2")]);
    let world = desk.fake.world();
    let shut = world.journal.iter().find(|e| matches!(e.action, Action::Fold(_))).unwrap();
    assert!(shut.at.since(out.began[1]) >= Duration::from_secs(2), "{:?}", world.journal);
}

/// An option that comes late is picked as one that was there at once: in the next step, or after a wait for it.
#[test]
fn an_option_that_comes_late_can_still_be_picked() {
    for late in [0, 1_500, 2_500, 3_500] {
        let next = [("click", "Plan", ""), ("click", "Team", "")];
        let waits = [("click", "Plan", ""), ("wait", "Team", "3"), ("click", "Team", "")];
        // A click looks for its control for about a second.
        for steps in [&next[..], &waits].into_iter().skip(usize::from(late > 1_500)) {
            let desk = plans(&["Free", "Team"]);
            {
                let mut world = desk.fake.world();
                world.apps[0].widgets[1].empty = late > 0;
                if late > 0 {
                    world.by_itself(1, Duration::from_millis(late), Does::Unfold(2));
                }
            }
            let text = desk.does(steps).text;
            let world = desk.fake.world();
            assert_eq!(world.apps[0].widgets[1].control.value, "Team", "{late}: {text}");
            assert!(!world.apps[0].widgets[1].open && !text.contains("list of options"), "{late}: {text}");
            // Not closed before that.
            let used = world.journal.iter().map(|e| &e.action).take(2).collect::<Vec<_>>();
            assert!(matches!(used[..], [Action::Unfold(_), Action::Pick { .. }]), "{late}: {used:?}");
        }
    }
    // One that never comes, and a control that does instead: the list is closed all the same.
    for name in ["Gold", "Later"] {
        let desk = plans(&["Free", "Team"]);
        {
            let mut world = desk.fake.world();
            world.apps[0].widgets[1].empty = true;
            world.apps[0].widgets.push(w(Role::Button, "Later").hidden());
            let n = world.apps[0].widgets.len() as u64;
            world.by_itself(1, Duration::from_millis(1_500), Does::Show(n, true));
        }
        let text = desk.does(&[("click", "Plan", ""), ("click", name, "")]).text;
        let world = desk.fake.world();
        assert!(!world.apps[0].widgets[1].open && !text.contains("list of options"), "{name}: {text}");
    }
}

/// It can't be closed, or can't be told to be: that is said.
#[test]
fn a_list_that_loads_and_cant_be_closed_is_told() {
    let desk = slow();
    desk.fake.world().by_itself(1, Duration::from_millis(990), Does::Nap(60_000));
    let out = desk.does(&[("click", "Plan", "")]);
    assert!(out.text.contains(MAY), "{} {:?}", out.text, desk.fake.world().journal);
}

/// The click got no answer, so it can still open the list once the app wakes.
#[test]
fn a_list_that_a_click_without_an_answer_can_still_open_is_told() {
    let desk = plans(&["Free", "Team"]);
    desk.fake.world().by_itself(1, Duration::from_millis(2), Does::Nap(60_000));
    let text = desk.does(&[("click", "Plan", "")]).text;
    assert!(text.contains(MAY), "{text}");
}

/// The app gives no answer just as the list is to be closed, and wakes again before the call ends.
#[test]
fn a_list_that_loads_is_closed_once_the_app_answers_again() {
    let mut closed = 0;
    for (from, long) in [900, 990, 1_002].into_iter().flat_map(|at| (1..170).map(move |n| (at, n * 100))) {
        let desk = slow();
        desk.fake.world().by_itself(1, Duration::from_millis(from), Does::Nap(long));
        let text = desk.does(&[("click", "Plan", "")]).text;
        let open = desk.fake.world().apps[0].widgets[1].open;
        assert!(!open || text.contains(MAY), "{from} {long}: {text}");
        closed += usize::from(!open);
    }
    assert!(closed > 170, "{closed}");
}

/// The app opens it only after the next step had it closed. It is closed again, or the receipt says that it may be open.
#[test]
fn a_list_that_opens_after_it_was_closed_is_not_taken_for_closed() {
    let steps = [("click", "Plan", ""), ("click", "Go", "")];
    let mut told = 0;
    for (manner, asked) in
        [(Manner::Handled, false), (Manner::Promised, false), (Manner::Quiet, false), (Manner::Quiet, true)]
    {
        let as_told = |desk| if asked { only_asked(desk) } else { desk };
        for late in (1..60).map(|n| n * 100) {
            let desk = as_told(slow());
            {
                let mut world = desk.fake.world();
                world.apps[0].manner = manner;
                world.twists.insert(1, Twist::Delay(late));
                // Closing what isn't open yet does nothing, and once it is open it loads.
                (late > 1_200).then(|| world.twists.insert(2, Twist::Drop));
            }
            let text = desk.does(&steps).text;
            desk.fake.pass(Duration::from_secs(8));
            let open = desk.fake.world().apps[0].widgets[1].open;
            assert!(!open || text.contains("Its list of options"), "{manner:?} {late}: {text}");
            // The call goes on for about two seconds.
            assert!(!open || late > 1_900, "{manner:?} {late}: {text}");
            told += usize::from(open);
        }
        // One whose options were seen is known to be open, and closed once it is closed.
        let desk = as_told(plans(&["Free", "Team"]));
        desk.fake.world().apps[0].manner = manner;
        let text = desk.does(&steps).text;
        assert!(folds(&desk).len() == 1 && !text.contains("list of options"), "{manner:?}: {text}");
    }
    assert!(told > 0);
}

/// The app gives no answer just as it is asked to open the list, or to close it, and opens it after that.
#[test]
fn a_list_that_opens_after_a_call_that_hung_is_not_taken_for_closed() {
    for opening in [true, false] {
        let mut told = 0;
        for late in (1..90).map(|n| n * 100) {
            let desk = slow();
            // It is asked twice to open it, unless the first gave no answer.
            let times = if opening { 1 } else { 2 };
            (1..=times).for_each(|n| drop(desk.fake.world().twists.insert(n, Twist::Delay(late))));
            let asked = AtomicUsize::new(0);
            let desk = through(desk, move |fake, permit, until| {
                let hangs = match permit.action() {
                    Action::Unfold(_) => opening,
                    Action::Fold(_) => !opening && asked.fetch_add(1, Ordering::SeqCst) == 0,
                    _ => false,
                };
                // It has heard that it is to open it, and not that it is to close it.
                let done = if hangs && !opening { None } else { Some(fake.act(permit, until)) };
                done.filter(|_| !hangs).unwrap_or(Err(Trouble::Hung))
            });
            let text = desk.does(&[("choose", "Plan", "Gold")]).text;
            desk.fake.pass(Duration::from_secs(12));
            let open = desk.fake.world().apps[0].widgets[1].open;
            assert!(!open || text.contains("Its list of options"), "{opening} {late}: {text}");
            told += usize::from(open);
        }
        assert!(told > 0, "{opening}");
    }
}

/// Its window closes, or the page goes elsewhere: with its control the list is gone.
#[test]
fn a_list_whose_control_is_gone_is_not_told() {
    for goes in [false, true] {
        let desk = slow();
        {
            let mut world = desk.fake.world();
            world.twists.insert(1, Twist::Drop);
            world.apps[0].manner = Manner::Quiet;
            let hides = if goes { vec![Does::Show(2, false)] } else { Vec::new() };
            world.apps[0].widgets[3].does = hides;
        }
        let text = desk.does(&[("click", "Plan", ""), ("click", "Go", "")]).text;
        assert_eq!(text.contains(MAY), !goes, "{text}");
    }
}

/// The click opens a page's own menu, or a panel with a search field: they are there for the next step, and in the answer.
#[test]
fn a_menu_or_a_panel_of_a_page_is_left_open() {
    let page = "https://example.com/";
    for button in [Role::Popup, Role::MenuButton] {
        for (inside, next) in [
            (Role::MenuItem, ("click", "Refresh", "")),
            (Role::Field, ("type", "Refresh", "Sam")),
            (Role::Combo, ("type", "Refresh", "Sam")),
        ] {
            // In an app's own window a button with a menu is as unlike a list.
            for at in [Some(page), None].into_iter().filter(|at| at.is_some() || button == Role::MenuButton) {
                let desk = || {
                    let all = [w(button, "Actions"), w(inside, "Refresh").hidden()];
                    let place = |c: Widget| if let Some(at) = at { c.at(at) } else { c };
                    let desk = form(all.map(place).to_vec());
                    if at.is_some() {
                        desk.fake.world().apps[0].app.kind = Kind::Browser;
                    }
                    desk.fake.world().by_itself(1, Duration::from_millis(100), Does::Show(3, true));
                    desk.person.yes.store(true, Ordering::SeqCst);
                    desk
                };
                let one = desk();
                let text = one.does(&[("click", "Actions", "")]).text;
                let there = text.contains("\"Refresh\"");
                assert!(there && !text.contains(MAY), "{button:?} {inside:?} {at:?}: {text}");
                assert!(folds(&one).is_empty(), "{button:?} {inside:?} {at:?}");
                let two = desk();
                let out = two.does(&[("click", "Actions", ""), next]);
                assert!(!out.failed && !out.text.contains(MAY), "{button:?} {inside:?} {at:?}: {}", out.text);
                assert!(folds(&two).is_empty(), "{button:?} {inside:?} {at:?}");
            }
        }
    }
}

/// In a page nobody can tell what it opens, if nothing came. So it isn't closed, and that is said.
#[test]
fn what_opens_nothing_in_a_page_is_told() {
    let plan = w(Role::Popup, "Plan").offers(&["Free", "Team"]).at("https://example.com/");
    let desk = form(vec![plan]);
    {
        let mut world = desk.fake.world();
        (world.apps[0].app.kind, world.apps[0].widgets[1].empty) = (Kind::Browser, true);
    }
    desk.person.yes.store(true, Ordering::SeqCst);
    let text = desk.does(&[("click", "Plan", "")]).text;
    assert!(text.lines().any(|l| l.starts_with("1. ") && l.contains(MAY)), "{text}");
    assert!(folds(&desk).is_empty(), "{text}");
}

/// A list that the person has open stays as it is, and doesn't keep ours from being closed.
#[test]
fn a_list_of_theirs_isnt_ours() {
    let plan = |name| w(Role::Popup, name).offers(&["Free", "Team"]);
    let desk = form(vec![plan("Theirs"), plan("Ours")]);
    {
        let mut world = desk.fake.world();
        world.apps[0].widgets[1].open = true;
        world.apps[0].widgets[2].empty = true;
    }
    let text = desk.does(&[("click", "Ours", "")]).text;
    assert_eq!(folds(&desk), [Id(1003)], "{text}");
    assert!(desk.fake.world().apps[0].widgets[1].open, "{text}");
    // Nor when something else is clicked.
    let desk = form(vec![plan("Theirs"), w(Role::Button, "Go")]);
    desk.fake.world().apps[0].widgets[1].open = true;
    let text = desk.does(&[("click", "Go", ""), ("click", "Go", "")]).text;
    assert!(folds(&desk).is_empty(), "{text}");
}

/// One list never shuts, and the next loads: each is closed or told by itself.
#[test]
fn one_that_stays_open_hides_no_other() {
    let plan = |name| w(Role::Popup, name).offers(&["Free", "Team"]);
    for order in [["Sticky", "Slow"], ["Slow", "Sticky"]] {
        let desk = form(order.map(plan).to_vec());
        for list in &mut desk.fake.world().apps[0].widgets[1..] {
            (list.reloads, list.empty) =
                if list.control.label == "Sticky" { (true, false) } else { (false, true) };
        }
        let text = desk.does(&[("click", "Sticky", ""), ("click", "Slow", "")]).text;
        let world = desk.fake.world();
        let slow = world.apps[0].widgets.iter().find(|w| w.control.label == "Slow").unwrap();
        assert!(
            !slow.open && text.matches("Its list of options stays open.").count() == 1,
            "{order:?}: {text}"
        );
        assert!(!text.contains(MAY), "{order:?}: {text}");
    }
}

/// Asked about something that came as the list was loading: the list is closed for the question, and not opened again.
#[test]
fn a_question_meanwhile_does_not_open_it_again() {
    let publish = w(Role::Button, "Publish").does(vec![Does::Record("published".into())]).hidden();
    let desk = &mut form(vec![w(Role::Popup, "Plan").offers(&["Free"]), publish]);
    desk.caller = common::known(Caller::at(Level::Ask));
    desk.person.yes.store(true, Ordering::SeqCst);
    {
        let mut world = desk.fake.world();
        world.apps[0].widgets[1].empty = true;
        world.by_itself(1, Duration::from_millis(1_500), Does::Show(3, true));
    }
    let out = desk.does(&[("click", "Plan", ""), ("click", "Publish", "")]);
    assert_eq!(desk.fake.world().apps[0].record, ["published"], "{}", out.text);
    let world = desk.fake.world();
    assert!(!world.apps[0].widgets[1].open, "{}", out.text);
    assert_eq!(world.journal.iter().filter(|e| matches!(e.action, Action::Unfold(_))).count(), 1);
}
