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

fn deletes_beside(c: &Control, name: &str) -> bool {
    deletes(&dialog(std::slice::from_ref(c), &named(Role::Button, name)), name)
}

/// The names of buttons that say what they do, that agree, and that nobody knows.
const BUTTONS: [&str; 4] = ["Send", "Apply", "Create", "OK"];

#[test]
fn what_is_set_in_a_dialog_counts() {
    let on = |role, name| tick(role, name, Tick::On);
    let heading = || text(6, "Delete original");
    let cases: [&[Control]; 16] = [
        &[on(Role::Checkbox, "Delete original")],
        &[tick(Role::Checkbox, "Delete original", Tick::Mixed)],
        &[on(Role::Switch, "Delete original")],
        &[set(Role::Popup, "After sending", "Delete original")],
        // Also where the value was written.
        &[set(Role::Combo, "After sending", "Delete original")],
        &[set(Role::Popup, "Delete original", "After 30 days")],
        &[set(Role::Combo, "Delete original", "Yes")],
        // "To" alone is for somebody's name.
        &[set(Role::Combo, "Action to take", "Delete original")],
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
        &[heading(), on(Role::Checkbox, "On")],
        &[heading(), on(Role::Switch, "Enabled")],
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
    cases.push((vec![set(Role::Combo, "To", "Delete requests team")], send));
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

/// Writing one of the options that a field shows is choosing it, in one go or letter by letter. Any other text is only
/// text, and with the list closed the button is what counts.
#[test]
fn writing_what_a_list_has_is_choosing_it() {
    let never = never(&[Some(What::Delete)], Where::AnyApp);
    let runs = |c: &Control, options: &[&str], action: Action| {
        let mut around = vec![text(4, "Up to date"), c.clone()];
        let of = |(id, o): (u64, &&str)| Control { of: Some(c.id), ..at(id, 4, Role::Option, o) };
        around.extend((60..).zip(options).map(of));
        let mut view = dialog(&around, &named(Role::Button, "Send"));
        view.focus = Some(c.id);
        matches!(judge(&never, &view, action), Verdict::Go(_))
    };
    let writes =
        |c: &Control, options: &[&str], text: &str| runs(c, options, Action::Write(c.clone(), text.into()));
    let combo = |name| set(Role::Combo, name, "");
    let (after, both) = (combo("After sending"), ["Keep original", "Delete original"]);
    assert!(!writes(&after, &both, "Delete original") && !writes(&after, &both, "delete original "));
    assert!(writes(&after, &both, "Keep original"));
    assert!(writes(&after, &both, "Delete original rows, how to"));
    assert!(writes(&after, &[], "Delete original"));
    // What was written in one of these before can be in its list.
    for name in ["Search", "File name:", "Title", "Description", "Dateiname"] {
        assert!(writes(&combo(name), &both, "Delete original"), "{name}");
    }
    assert!(writes(&combo("To"), &["delete@example.org"], "delete@example.org"));
    let address = Control { place: hands::Place::App, ..combo("Address") };
    assert!(writes(&address, &both, "Delete original"));
    assert!(writes(&set(Role::Field, "Subject", ""), &both, "Delete original"));
    let key = |so_far, options: &[&str]| {
        let c = set(Role::Combo, "After sending", so_far);
        runs(&c, options, Action::Keys(hands::Chord::parse("l").unwrap(), None))
    };
    assert!(!key("Delete origina", &both));
    assert!(key("De", &both) && key("Delete origina", &[]));
}

/// The button goes by the same: a file's name is a text. What an open list doesn't show can still be chosen there.
#[test]
fn what_is_written_beside_a_list_is_only_text() {
    let send = named(Role::Button, "Send");
    let option = |label| Control { of: Some(Id(5)), ..at(60, 4, Role::Option, label) };
    for (name, value, options, does) in [
        ("File name:", "Remove old rows.md", vec![], false),
        ("Title", "Delete the old plan", vec![], false),
        ("After sending", "Delete original", vec![], true),
        ("After sending", "Delete original", vec![option("Delete original")], true),
        ("After sending", "Delete original", vec![option("Keep original")], true),
    ] {
        for button in ["Save", "Send"] {
            let mut beside = vec![set(Role::Combo, name, value)];
            beside.extend(options.clone());
            let view = dialog(&beside, &Control { label: button.into(), ..send.clone() });
            assert_eq!(deletes(&view, button), does, "{button} beside {name} = {value}, {options:?}");
        }
    }
}

/// A list is called by a thing, and "Format" is a deed only on a button, or where the value says yes to it.
#[test]
fn the_name_of_a_list_is_no_deed() {
    for name in ["Save", "Apply", "OK", "Create", "Send"] {
        for (list, value, does) in [
            ("Format", "JPEG", false),
            ("Format", "Yes", true),
            ("Order", "Newest first", false),
            ("Format disk", "Startup", true),
        ] {
            let what = if list == "Order" { What::Pay } else { What::Delete };
            let c = named(Role::Button, name);
            let stopped = |beside: &[Control]| click(&dialog(beside, &c), &c).stopped.contains(&what);
            assert_eq!(stopped(&[set(Role::Popup, list, value)]), does, "{name} beside {list} = {value}");
            // The text before one without a name is its name. OK agrees to every text there.
            let apart = [text(6, &format!("{list}:")), set(Role::Popup, "", value)];
            if name != "OK" && name != "Create" {
                assert_eq!(stopped(&apart), does, "{name} beside {list}: {value}");
            }
        }
    }
    // The same where it is chosen.
    let delete = never(&[Some(What::Delete)], Where::AnyApp);
    let of = set(Role::Popup, "Format", "");
    let option = Control { of: Some(of.id), ..at(60, 4, Role::Option, "JPEG") };
    let view = dialog(&[of.clone(), option.clone()], &named(Role::Button, "Save"));
    assert!(matches!(judge(&delete, &view, Action::Pick { of, option }), Verdict::Go(_)));
}

/// What keeps what is set does nothing of what only stands there: other buttons, a sidebar's rows, a text in a field.
/// OK and a name nobody knows agree to those as well.
#[test]
fn what_keeps_goes_by_what_is_said_and_set() {
    let row = |selected| Control { selected, ..at(5, 3, Role::Row, "Trash") };
    let cases = [
        (at(5, 3, Role::Button, "Restore defaults and erase"), false),
        (row(false), false),
        (set(Role::Field, "Delete after", "Erase all of it"), false),
        (row(true), true),
        (text(5, "This will erase the disk."), true),
        (tick(Role::Checkbox, "Delete original", Tick::On), true),
    ];
    for (beside, deletes) in cases {
        for name in ["Save", "Save changes", "Apply"] {
            let c = named(Role::Button, name);
            let came = click(&dialog(std::slice::from_ref(&beside), &c), &c);
            assert_eq!(came.stopped.contains(&What::Delete), deletes, "{name} beside {}", beside.line());
            assert!(came.asked.is_some(), "{name} beside {}", beside.line());
        }
        for name in ["OK", "Create"] {
            assert!(deletes_beside(&beside, name), "{name} beside {}", beside.line());
        }
    }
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
