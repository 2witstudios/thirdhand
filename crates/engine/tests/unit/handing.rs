use super::*;
use crate::rules::{Caller, Where};
use crate::table::Need;

/// Nobody is asked about a press that only selects. What else there is to ask is asked all the same.
#[test]
fn only_a_question_about_files_is_spared() {
    let dialog = Control { id: Id(1), role: Role::Dialog, ..Control::default() };
    let row = Control { id: Id(2), role: Role::Row, depth: 1, ..Control::default() };
    let mut window = FileWindow::found(None, Id(3), None);
    (window.page, window.rows) = (Some(Place::page("https://example.com/", None)), vec![row.id]);
    let open = Control { id: Id(3), role: Role::Button, depth: 1, ..Control::default() };
    let view =
        View { controls: vec![dialog, row.clone(), open], file_windows: vec![window], ..View::default() };
    let table = Table::new(Caller::default(), Vec::new());
    let may = |whats: &[Option<What>]| {
        let open = whats.iter().map(|what| Need { what: *what, spot: Where::AnySite }).collect();
        let ruling = Ruling { answer: Answer::Ask, by: Vec::new(), lets: Vec::new(), open };
        may_look(&table, &Action::Press(row.clone()), &view, &ruling)
    };
    let files = Some(What::Upload);
    assert!(may(&[files]));
    for other in [Some(What::Front), Some(What::Delete), None] {
        assert!(!may(&[files, other]) && !may(&[other, files]) && !may(&[other]), "{other:?}");
    }
}
