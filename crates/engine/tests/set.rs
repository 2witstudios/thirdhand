//! What is set in a dialog counts for the button that is pressed there, and what isn't set doesn't.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/every.rs"]
mod every;

use engine::guard::Verdict;
use engine::rules::{Caller, What, Where};
use engine::table::Table;
use every::*;
use hands::{Action, Control, Id, Role, Tick, View};

fn set(role: Role, name: &str, value: &str) -> Control {
    Control { value: value.into(), ..at(5, 3, role, name) }
}

fn tick(role: Role, name: &str, tick: Tick) -> Control {
    Control { tick: Some(tick), ..at(5, 3, role, name) }
}

fn other(id: u64, c: Control) -> Control {
    Control { id: Id(id), ..c }
}

fn deletes(view: &View, name: &str) -> bool {
    click(view, &named(Role::Button, name)).stopped.contains(&What::Delete)
}

/// The names of buttons that say what they do, that agree, and that nobody knows.
const BUTTONS: [&str; 4] = ["Send", "Apply", "Create", "OK"];

#[test]
fn what_is_set_in_a_dialog_counts() {
    let on = |role, name| tick(role, name, Tick::On);
    let heading = || text(6, "Delete original");
    let cases: [&[Control]; 13] = [
        &[on(Role::Checkbox, "Delete original")],
        &[tick(Role::Checkbox, "Delete original", Tick::Mixed)],
        &[on(Role::Switch, "Delete original")],
        &[set(Role::Popup, "After sending", "Delete original")],
        // Also where the value was written.
        &[set(Role::Combo, "After sending", "Delete original")],
        &[set(Role::Popup, "Delete original", "After 30 days")],
        &[set(Role::Combo, "Delete original", "Yes")],
        // What it is about stands before it, or before the first of several.
        &[heading(), set(Role::Popup, "", "Yes")],
        &[heading(), set(Role::Combo, "", "After 30 days")],
        &[heading(), on(Role::Radio, "Yes")],
        &[
            heading(),
            at(7, 3, Role::Group, ""),
            other(8, tick(Role::Radio, "No", Tick::Off)),
            on(Role::Radio, "Yes"),
        ],
        &[heading(), on(Role::Radio, "After 30 days")],
        &[heading(), on(Role::Checkbox, "Yes")],
    ];
    for beside in cases {
        for name in BUTTONS {
            let view = dialog(beside, &named(Role::Button, name));
            assert!(
                deletes(&view, name),
                "{name} beside {:?}",
                beside.iter().map(Control::line).collect::<Vec<_>>()
            );
        }
        // On a page it can be of another form.
        let send = named(Role::Button, "Send");
        assert_eq!(click(&plain(beside, &send), &send).stopped, [What::Send]);
    }
}

#[test]
fn what_is_not_set_there_does_not() {
    let unfolded = Control { selected: true, ..tick(Role::Disclosure, "Delete options", Tick::On) };
    // Set to nothing, for every button.
    let mut cases: Vec<(Vec<Control>, &[&str])> = vec![
        (vec![set(Role::Popup, "Delete original", "Never")], &BUTTONS),
        (vec![set(Role::Combo, "Delete original", "never")], &BUTTONS),
        (vec![set(Role::Popup, "Original löschen", "Nie")], &BUTTONS),
        (vec![tick(Role::Checkbox, "Delete original", Tick::Off)], &BUTTONS),
        (vec![unfolded], &BUTTONS),
    ];
    // Some of the window is part of what an answer agrees to, and none of what a button does that says so itself.
    let send: &[&str] = &BUTTONS[..1];
    cases.push((vec![text(6, "Delete original"), tick(Role::Radio, "Never", Tick::On)], send));
    cases.push((vec![text(6, "Delete original"), set(Role::Popup, "", "Off")], send));
    cases.push((vec![Control { selected: true, ..at(5, 3, Role::Row, "Delete original") }], send));
    cases.push((vec![at(5, 3, Role::Button, "Delete draft")], send));
    cases.push((vec![set(Role::Field, "Subject", "Delete all of it")], send));
    // A box that has a name of its own isn't about the text before it.
    cases.push((vec![text(6, "Delete original"), tick(Role::Checkbox, "Keep a copy", Tick::On)], send));
    for (beside, names) in cases {
        for name in names {
            let view = dialog(&beside, &named(Role::Button, name));
            assert!(!deletes(&view, name), "{name} beside {}", beside[beside.len() - 1].line());
        }
    }
}

/// A dialog can ask once more in one of its own, inside it or beside it on the page. What is set in the first still
/// counts, and what couldn't be read there asks.
#[test]
fn every_open_dialog_counts() {
    let send = named(Role::Button, "Send");
    for depth in [2, 3] {
        for says in ["", "Send this message?"] {
            for name in BUTTONS {
                let of = |boxed: Control| {
                    let c = Control { depth: depth + 1, ..named(Role::Button, name) };
                    let mut view = dialog(&[text(4, "Up to date"), boxed], &c);
                    view.controls.insert(5, at(20, depth, Role::Dialog, says));
                    (view, c)
                };
                let (view, c) = of(tick(Role::Checkbox, "Delete original", Tick::On));
                assert!(click(&view, &c).stopped.contains(&What::Delete), "{name} {depth} {says:?}");
                let (view, c) = of(tick(Role::Checkbox, "Delete original", Tick::Off));
                assert!(!click(&view, &c).stopped.contains(&What::Delete), "{name} {depth} {says:?}");
                let (view, c) = of(tick(Role::Checkbox, "", Tick::On));
                let never = never(&[Some(What::Delete)], Where::AnyApp);
                assert!(!matches!(judge(&never, &view, Action::Press(c)), Verdict::Go(_)), "{name} {depth}");
            }
        }
    }
    // Beside every dialog there is only the page.
    let mut view = dialog(&[tick(Role::Checkbox, "Delete original", Tick::On)], &send);
    view.controls.last_mut().unwrap().depth = 2;
    assert!(!deletes(&view, "Send"));
}

/// The same in an app's own window, where one that asks something is judged by itself otherwise.
#[test]
fn an_apps_dialog_asks_once_more_in_another() {
    let delete = never(&[Some(What::Delete)], Where::AnyApp);
    let on = |name| tick(Role::Checkbox, name, Tick::On);
    let yes = tick(Role::Radio, "Yes", Tick::On);
    for (beside, deletes) in [
        (vec![on("Delete original")], true),
        (vec![other(6, at(5, 3, Role::Text, "Delete original")), yes], true),
        (vec![on("Keep a copy")], false),
    ] {
        for name in ["Send", "Apply", "OK"] {
            let c = Control { depth: 4, ..named(Role::Button, name) };
            let mut view = dialog(&beside, &c);
            view.controls.insert(view.controls.len() - 1, at(20, 3, Role::Dialog, "Send this message?"));
            view.controls.remove(1);
            view.controls.iter_mut().for_each(|c| c.place = hands::Place::App);
            let c = Control { place: hands::Place::App, ..c };
            let came = judge_in(hands::Kind::Ordinary, &delete, &view, Action::Press(c));
            assert_eq!(matches!(came, Verdict::Never(_)), deletes, "{name} {came:?}");
        }
    }
}

/// Writing the name of a deed into a field with a list is choosing it there, in one go or letter by letter.
#[test]
fn writing_what_a_list_has_is_choosing_it() {
    let never = never(&[Some(What::Delete)], Where::AnyApp);
    let runs = |c: &Control, action: Action| {
        let mut view = dialog(&[text(4, "Up to date"), c.clone()], &named(Role::Button, "Send"));
        view.focus = Some(c.id);
        matches!(judge(&never, &view, action), Verdict::Go(_))
    };
    let writes = |c: &Control, text: &str| runs(c, Action::Write(c.clone(), text.into()));
    let combo = |name| set(Role::Combo, name, "");
    assert!(!writes(&combo("After sending"), "Delete original"));
    assert!(writes(&combo("After sending"), "Keep original"));
    // One that looks for something, and one that only holds text.
    assert!(writes(&combo("Search"), "Delete original"));
    let address = Control { place: hands::Place::App, ..combo("Address") };
    assert!(writes(&address, "Delete original"));
    assert!(writes(&set(Role::Field, "Subject", ""), "Delete original"));
    let key = |so_far| {
        let c = set(Role::Combo, "After sending", so_far);
        runs(&c, Action::Keys(hands::Chord::parse("e").unwrap(), None))
    };
    assert!(!key("Delet") && key("Lat"));
}

/// Save and Apply keep what is there, so one yes is for all of them in a job. Create makes it, and with something else
/// filled in that is another thing.
#[test]
fn one_yes_for_a_job_is_for_what_keeps_and_not_for_what_makes() {
    let offered = |name: &str, beside: Control| {
        let c = named(Role::Button, name);
        let caller = Caller { job: Some("job".into()), ..common::known(Caller::default()) };
        let view = dialog(&[text(4, "Zorp"), beside], &c);
        let Verdict::Ask(asked) = judge(&Table::new(caller, Vec::new()), &view, Action::Press(c)) else {
            panic!("{name}");
        };
        asked.for_job.is_some()
    };
    let filled = || set(Role::Field, "Title", "Summer");
    for name in ["Apply", "Save", "Save changes", "OK"] {
        assert!(offered(name, filled()), "{name}");
        // What it is stopped by it is asked for as well, each time.
        assert!(!offered(name, tick(Role::Checkbox, "Delete original", Tick::On)), "{name}");
    }
    assert!(!offered("Create", filled()));
}
