//! What a dialog's title says counts for the button that does it.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use engine::guard::{Guard, Verdict};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::table::Table;
use hands::{Action, App, Control, Id, Kind, Role, View};

/// Whether this button of a dialog with this title is stopped where such a step is never allowed.
fn stops(title: &str, button: &str, what: What) -> bool {
    let c = |id, role, label: &str, depth| Control {
        id: Id(id),
        role,
        label: label.into(),
        depth,
        ..Control::default()
    };
    let controls = vec![
        c(1, Role::Window, "Window", 0),
        c(2, Role::Dialog, title, 1),
        c(3, Role::Field, "Name", 2),
        c(4, Role::Button, button, 2),
        c(5, Role::Button, "Close", 2),
    ];
    let mut caller = common::known(Caller::at(Level::Full));
    let never = common::allows("never", Some(what), Where::AnyApp);
    caller.layers[0].rules.push(Rule { answer: Answer::Never, place: None, ..never });
    let app = App {
        run: 1,
        name: "App".into(),
        key: "test.app".into(),
        kind: Kind::Ordinary,
        running: true,
        installed: true,
    };
    let view = View { controls, ..View::default() };
    let click = Action::Press(view.controls[3].clone());
    let case = common::case(app, click, &view);
    !matches!(Guard::default().judge(&Table::new(caller, Vec::new()), case, None), Verdict::Go(_))
}

/// Every button that may be the one that does it. "Copy" does what it says.
const DOES: [&str; 8] = ["Start", "OK", "Save", "Apply", "Continue", "Done", "Next", "Finish"];

#[test]
fn a_title_says_what_its_button_does() {
    for (title, what) in [
        ("Format USB Drive (E:)", What::Delete),
        ("Format PHOTOS (E:)", What::Delete),
        ("Format Local Disk (C:)", What::Delete),
        ("Format Partition", What::Delete),
        ("Format SD card", What::Delete),
        ("Erase disk", What::Delete),
        ("Delete recurring event", What::Delete),
        ("Send files", What::Send),
    ] {
        let missed: Vec<_> = DOES.into_iter().filter(|button| !stops(title, button, what)).collect();
        assert!(missed.is_empty(), "{title}: {missed:?}");
        assert!(!stops(title, "Copy", what), "{title}");
    }
}

#[test]
fn a_title_that_only_names_a_thing_stops_nothing() {
    let titles =
        ["Format Cells", "Format Axis", "Format Text", "Order details", "Send settings", "Payment method"];
    for title in titles {
        for button in DOES {
            for what in [What::Delete, What::Send, What::Pay] {
                assert!(!stops(title, button, what), "{title}: {button}");
            }
        }
    }
}

/// The guard's description says "a card".
#[test]
fn a_card_by_any_name_is_erased() {
    let titles = ["Format Card", "Format SSD", "Format microSD", "Quick Format E:", "Format phone storage"];
    let missed: Vec<_> = titles.into_iter().filter(|t| !stops(t, "Start", What::Delete)).collect();
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn a_drive_is_known_by_its_letter_however_it_is_written() {
    let titles = [
        "Format E:\\",
        "Format (E:)?",
        "Format “E:”",
        "Format \"PHOTOS (E):\"",
        "Format E：",
        "Format Ｅ:",
        "Format E\u{200b}:",
        "Format E∶",
        "Format E :",
        "Format e:/",
        "Format: E:",
        "Formatting E:\\",
        "Formatieren von E:\\",
        "Volume (E:) formatieren",
        "Do you want to format E:?",
    ];
    let missed: Vec<_> = titles.into_iter().filter(|t| !stops(t, "Start", What::Delete)).collect();
    assert!(missed.is_empty(), "{missed:?}");
}

/// Only a drive's letter is one: it stands before a colon.
#[test]
fn a_letter_that_is_no_drive_erases_nothing() {
    let titles =
        ["Format Column A", "Format Axis Y", "Format Plan B", "Format as: Text", "Format size A4: Text"];
    let stopped: Vec<_> = titles.into_iter().filter(|t| stops(t, "OK", What::Delete)).collect();
    assert!(stopped.is_empty(), "{stopped:?}");
}

/// A time and a file's path have a letter and a colon too. What follows the colon at once makes it no drive.
#[test]
fn a_time_or_a_path_beside_the_word_format_is_no_drive() {
    let titles = [
        "Date format h:mm",
        "Copy to USB (E:)",
        "Format h:mm",
        "Time format: h:mm a",
        "Saved in PDF format at C:\\Reports.",
        "Choose a format for C:\\Reports\\x.csv",
    ];
    let stopped: Vec<_> = titles.into_iter().filter(|t| stops(t, "Save", What::Delete)).collect();
    assert!(stopped.is_empty(), "{stopped:?}");
}

/// These stopped at 1b4a413, where the letter and its colon were enough.
#[test]
fn a_drive_is_known_wherever_the_word_stands() {
    let titles = [
        "Full format E:",
        "Low level format E:",
        "E: will be formatted",
        "Drive E: is about to be formatted.",
        "Really format E:?",
        "Drive (E:) - Format",
    ];
    let missed: Vec<_> = titles.into_iter().filter(|t| !stops(t, "Start", What::Delete)).collect();
    assert!(missed.is_empty(), "{missed:?}");
}
