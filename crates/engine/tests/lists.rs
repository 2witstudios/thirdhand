//! A field with a list of its own: what stands in it was chosen or written, and nobody can tell which.
#![allow(clippy::unwrap_used)]

mod common;

use common::Desk;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use hands::fake::{Does, FakeApp, w};
use hands::{Control, Id, Kind, Role};

/// Presses this under such a field, where deleting is never allowed. Whether it ran.
fn runs(field: &str, holds: &str, shown: &[&str], button: &str) -> bool {
    let mut widgets =
        vec![w(Role::Window, "Mail"), w(Role::Dialog, "Mail"), w(Role::Combo, field).holds(holds)];
    widgets.extend(shown.iter().map(|option| {
        let mut option = w(Role::Option, option);
        option.control = Control { of: Some(Id(3)), ..option.control };
        option
    }));
    widgets.push(w(Role::Button, button).does(vec![Does::Record("done".into())]));
    widgets[2..].iter_mut().for_each(|one| one.control.depth = 2);
    let mut app = FakeApp::new(1, "Mail", widgets);
    app.app.kind = Kind::Ordinary;
    let mut desk = Desk::new(vec![app]);
    let never = common::allows("never", Some(What::Delete), Where::AnyApp);
    desk.caller = common::known(Caller::at(Level::Full));
    desk.caller.layers[0].rules.push(Rule { answer: Answer::Never, place: None, ..never });
    desk.does(&[("click", button, "")]);
    desk.record() == ["done"]
}

#[test]
fn a_setting_is_one_whatever_its_list_is_called() {
    let fields = ["File", "Message", "Archive", "Comments", "Label", "After sending"];
    for (field, button) in fields.iter().flat_map(|f| [(*f, "Send"), (*f, "Save")]) {
        assert!(!runs(field, "Delete after sending", &[], button), "{field}, {button}");
        assert!(runs(field, "Keep after sending", &[], button), "{field}, {button}");
    }
}

/// A long list shows a part of itself, and what was chosen needn't be there.
#[test]
fn an_open_list_need_not_show_what_was_chosen() {
    for shown in [&["Keep", "Move to Archive"][..], &["Keep", "Delete after sending"]] {
        assert!(!runs("After sending", "Delete after sending", shown, "Send"), "{shown:?}");
    }
}

#[test]
fn a_name_is_only_a_text() {
    for field in ["File name", "Title", "Subject", "Search", "Name"] {
        assert!(runs(field, "Delete after sending", &[], "Save"), "{field}");
        assert!(runs(field, "Pay slip May.pdf", &["Pay slip April.pdf"], "Save"), "{field}");
    }
}
