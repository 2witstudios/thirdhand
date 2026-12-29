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

/// Two windows for files, of two pages, and one of these isn't told: only what is in the other's goes, and no key.
#[test]
fn each_window_for_files_goes_by_the_page_that_asked_for_it() {
    let c = |id: u64, role, depth, page: Option<&str>| {
        let place = page.map(|page| Place::page(page, None)).unwrap_or_default();
        Control { id: Id(id), role, depth, place, ..Control::default() }
    };
    let [shop, bank] = ["https://example.com/", "https://bank.example.org/"];
    let (row, theirs) = (c(4, Role::Row, 1, None), c(7, Role::Row, 1, None));
    let asks = |open, row: &Control, page| FileWindow {
        page: Some(Place::page(page, None)),
        rows: vec![row.id],
        ..FileWindow::found(None, Id(open), None)
    };
    let controls = vec![
        c(1, Role::Window, 0, None),
        c(2, Role::Page, 1, Some(shop)),
        c(6, Role::Dialog, 0, None),
        theirs.clone(),
        c(8, Role::Button, 1, None),
        c(3, Role::Dialog, 0, None),
        row.clone(),
        c(5, Role::Button, 1, None),
        c(9, Role::Window, 0, None),
    ];
    let covered = Some(crate::COVERED);
    let view = View {
        controls,
        file_windows: vec![asks(8, &theirs, bank), asks(5, &row, shop)],
        pageless: vec![(Id(9), covered)],
        focus: Some(row.id),
        ..View::default()
    };
    let why = |action| crate::done_on::undrawn(&action, &view);
    assert_eq!(why(Action::Press(row.clone())), None);
    assert_eq!(why(Action::Press(theirs)), covered);
    assert_eq!(why(Action::Keys(crate::chord::Chord::parse("return").unwrap(), Some(row))), covered);
}
