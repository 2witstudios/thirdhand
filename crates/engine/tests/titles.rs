//! What a dialog says and is called counts for the button that does it, and for no other.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use engine::guard::{Guard, Verdict};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::table::Table;
use hands::{Action, App, Control, Id, Kind, Role, View};

/// Whether this button of a dialog with this title is stopped where such a step is never allowed.
fn stops(title: &str, button: &str, what: What) -> bool {
    let never = common::allows("never", Some(what), Where::AnyApp);
    let mut caller = common::known(Caller::at(Level::Full));
    caller.layers[0].rules.push(Rule { answer: Answer::Never, place: None, ..never });
    let field = vec![(Role::Field, "Name")];
    !matches!(judge(title, field, button, caller), Verdict::Go(_))
}

/// Whether the person is asked about this button under these texts.
fn asks(texts: &[&str], button: &str) -> bool {
    let text = texts[1..].iter().map(|t| (Role::Text, *t)).collect();
    !matches!(judge(texts[0], text, button, common::known(Caller::default())), Verdict::Go(_))
}

fn judge(title: &str, inside: Vec<(Role, &str)>, button: &str, caller: Caller) -> Verdict {
    let c = |id, role, label: &str, depth| Control {
        id: Id(id),
        role,
        label: label.into(),
        depth,
        ..Control::default()
    };
    let mut controls = vec![
        c(1, Role::Window, "Window", 0),
        c(2, Role::Dialog, title, 1),
        c(3, Role::Button, button, 2),
        c(4, Role::Button, "Close", 2),
    ];
    let inside = (5..).zip(inside).filter(|(_, (_, label))| !label.is_empty());
    controls.extend(inside.map(|(id, (role, label))| c(id, role, label, 2)));
    let app = App {
        run: 1,
        name: "App".into(),
        key: "test.app".into(),
        kind: Kind::Ordinary,
        running: true,
        installed: true,
    };
    let view = View { controls, ..View::default() };
    let click = Action::Press(view.controls[2].clone());
    let case = common::case(app, click, &view);
    Guard::default().judge(&Table::new(caller, Vec::new()), case, None)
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

/// As word processors, editors and picture editors ask it.
#[test]
fn saving_what_a_closing_window_asks_about_is_only_saving() {
    let lost = "Your changes will be lost if you don’t save them.";
    for texts in [
        ["", "Do you want to save the changes you made to “Report”?", lost],
        ["Save Document?", "Save changes to document “Delete all.odt” before closing?", lost],
        [
            "Save Changes?",
            "Open documents contain unsaved changes.",
            "Changes which are not saved will be permanently lost.",
        ],
        [
            "Close Garden",
            "Save the changes to image 'Garden' before closing?",
            "If you don't save the image, changes from the last minute will be lost.",
        ],
        ["Letters", "Do you want to save changes to Untitled?", ""],
    ] {
        assert!(!asks(&texts, "Save"), "{texts:?}");
        assert!(asks(&texts, "Don't Save"), "{texts:?}");
    }
    for texts in [
        ["Close", "Save the changes and send them to Ana?", lost],
        ["Close", "Do you want to save the changes?", "Saving replaces the shared copy."],
        ["Close", "Do you want to save the changes?", "Everyone will be notified."],
        ["Close", "Do you want to save the changes?", "Without saving nothing is sent. Saving publishes it."],
        ["Close", "Do you want to save the changes?", "Saving costs $5.00."],
        ["Close", "The old versions will be lost.", "Go on?"],
        ["Close", "Unsaved changes will be lost.", ""],
        ["Delete old versions", "Do you want to save the changes?", lost],
    ] {
        assert!(asks(&texts, "Save"), "{texts:?}");
    }
}

#[test]
fn refusing_under_a_warning_does_nothing() {
    let anyway = "Do you want to send it anyway?";
    for says in ["This message has no subject.", "The attachment is large.", "This can't be undone."] {
        assert!(!asks(&["", says, anyway], "Cancel"), "{says}");
        assert!(asks(&["", says, anyway], "Send"), "{says}");
    }
    for says in [
        "If you cancel, your account ends.",
        "Otherwise it goes out tonight.",
        "It will be published unless you agree.",
        "Cancel ends the plan.",
        "If you stop here, all of it is gone tonight.",
    ] {
        assert!(asks(&["", says, anyway], "Cancel"), "{says}");
    }
    assert!(!asks(&["Replace or Skip Files", "There is a file named “plan.pdf”"], "Skip this file"));
    assert!(asks(&["Copy", "Every file you skip is deleted from both folders."], "Skip this file"));
}
