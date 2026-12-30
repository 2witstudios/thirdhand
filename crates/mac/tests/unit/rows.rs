//! Rows whose parts are used again for other rows.

use super::*;

/// Two people, each with a button to remove them, a mark and a field. Which row the parts of the second stand in is for
/// the test to change, as AppKit does when a table is scrolled.
fn two_people(second: &str) -> Fake {
    let mut w = Fake::default();
    w.has(0, "AXTable", "People", "", &[1, 2]);
    w.rows.insert(0, Rows { all: vec![1, 2], in_view: vec![2] });
    for (row, name) in [(1, "Anna"), (2, second)] {
        let n = row * 10;
        w.has(row, "AXRow", "", "", &[n, n + 1, n + 2, n + 3]);
        w.has(n, "AXStaticText", "", name, &[]);
        w.has(n + 1, "AXButton", "Remove", "", &[]);
        w.has(n + 2, "AXCheckBox", "Marked", "0", &[]);
        w.has(n + 3, "AXTextField", "Note", "", &[]);
    }
    w
}

fn number(kept: &mut Kept<u32>, el: u32) -> Id {
    kept.id(&el, false)
}

#[test]
fn a_button_that_now_stands_in_another_row_has_another_number() {
    let (mut w, mut kept) = (two_people("Bob"), Kept::new());
    w.read(&mut kept, Scope::Whole);
    let annas = number(&mut kept, 11);
    // Anna's row is out of view now, and its button was used again for Bob's.
    w.all.get_mut(&2).unwrap().children = vec![20, 11, 22, 23];
    w.all.get_mut(&1).unwrap().children = vec![10, 21, 12, 13];
    let all = w.read(&mut kept, Scope::Visible);
    assert_eq!(kept.el(annas), None, "whoever was told of Anna's button doesn't get Bob's");
    let ids: HashSet<Id> = all.iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), all.len(), "no two have one number");
    // Anna's row was read afresh, so that its button now can be used.
    let anna = all.iter().position(|c| c.label.starts_with("Anna")).unwrap();
    assert_eq!((all[anna + 1].label.as_str(), all[anna + 1].id), ("Remove", number(&mut kept, 21)));
}

#[test]
fn just_before_it_is_used_a_button_has_to_stand_where_it_was_told() {
    for change in 0..4 {
        let (mut w, mut kept) = (two_people("Bob"), Kept::new());
        w.read(&mut kept, Scope::Whole);
        let was = number(&mut kept, 11);
        let now = |w: &Fake, kept: &mut Kept<u32>| again(w, kept, &11).map(|c| c.id);
        assert_eq!(now(&w, &mut kept), Ok(was), "nothing has changed");
        match change {
            // Another row has it now.
            0 => {
                w.all.get_mut(&2).unwrap().children = vec![20, 11, 22, 23];
                w.all.get_mut(&1).unwrap().children = vec![10];
            }
            // Its own row is somebody else's.
            1 => w.all.get_mut(&10).unwrap().value = "Carl".into(),
            // The row doesn't say whose it is any more.
            2 => w.all.get_mut(&10).unwrap().unread.value = true,
            _ => drop(w.lost.insert(10, Lost::Unclear)),
        }
        // Somebody else may read it first, and the old number is still nothing.
        for _ in 0..2 {
            assert_ne!(now(&w, &mut kept), Ok(was), "{change}");
            assert_eq!(kept.el(was), None, "{change}");
        }
    }
}

#[test]
fn a_row_stays_the_same_as_its_parts_are_used() {
    let (mut w, mut kept) = (two_people("Bob"), Kept::new());
    let first = w.read(&mut kept, Scope::Whole);
    let ids = |all: &[Control]| all.iter().map(|c| c.id).collect::<Vec<_>>();
    w.all.get_mut(&12).unwrap().value = "1".into();
    assert_eq!(ids(&first), ids(&w.read(&mut kept, Scope::Whole)));
    let (button, note) = (number(&mut kept, 21), number(&mut kept, 13));
    kept.wrote = Some(Wrote { field: note, text: "called".into() });
    w.all.get_mut(&13).unwrap().value = "called".into();
    assert_eq!(ids(&first), ids(&w.read(&mut kept, Scope::Whole)));
    // That holds once, and for what we did.
    w.all.get_mut(&13).unwrap().value = "Carl's".into();
    w.all.get_mut(&21).unwrap().label = "Removing".into();
    w.read(&mut kept, Scope::Whole);
    assert_eq!((kept.el(note), kept.el(button)), (None, None));
}

/// A list of files, each a button with its name and one to delete it, as many lists of links are.
#[test]
fn a_row_known_only_by_a_buttons_name_is_another_when_that_changes() {
    let mut w = Fake::default();
    w.has(0, "AXTable", "Files", "", &[1]);
    w.rows.insert(0, Rows { all: vec![1], in_view: vec![1] });
    w.has(1, "AXRow", "", "", &[10, 11]);
    w.has(10, "AXButton", "anna.pdf", "", &[]);
    w.has(11, "AXButton", "Delete", "", &[]);
    let mut kept = Kept::new();
    w.read(&mut kept, Scope::Whole);
    let annas = number(&mut kept, 11);
    w.all.get_mut(&10).unwrap().label = "bob.pdf".into();
    let now = again(&w, &mut kept, &11).unwrap();
    assert_ne!(now.id, annas, "the number of Anna's Delete is Bob's now");
}

/// Nothing came of what was to be written: the app refused it, or a key changed nothing. Files are called by a field here,
/// as Finder has them.
#[test]
fn a_field_that_nothing_was_written_in_excuses_no_other_row() {
    let mut w = Fake::default();
    w.has(0, "AXTable", "Files", "", &[1]);
    w.rows.insert(0, Rows { all: vec![1], in_view: vec![1] });
    w.has(1, "AXRow", "", "", &[10, 11]);
    w.has(10, "AXTextField", "", "anna.pdf", &[]);
    w.has(11, "AXButton", "Delete", "", &[]);
    let mut kept = Kept::new();
    w.read(&mut kept, Scope::Whole);
    let annas = number(&mut kept, 11);
    let field = number(&mut kept, 10);
    kept.wrote = Some(Wrote { field, text: "carl.pdf".into() });
    // Read any number of times since, and nothing has changed.
    for _ in 0..3 {
        w.read(&mut kept, Scope::Whole);
    }
    w.all.get_mut(&10).unwrap().value = "bob.pdf".into();
    let now = again(&w, &mut kept, &11).unwrap();
    assert_ne!(now.id, annas, "the number of Anna's Delete is Bob's now");
}

/// Icons without a name, each with a button to delete it. Only the place in the table tells them apart.
#[test]
fn a_row_that_says_nothing_is_known_by_its_place() {
    let mut w = Fake::default();
    w.has(0, "AXTable", "Files", "", &[1, 2]);
    w.rows.insert(0, Rows { all: vec![1, 2], in_view: vec![1, 2] });
    w.has(1, "AXRow", "", "", &[10]);
    w.has(10, "AXButton", "Delete", "", &[]);
    w.has(2, "AXRow", "", "", &[]);
    let mut kept = Kept::new();
    w.read(&mut kept, Scope::Whole);
    let was = number(&mut kept, 10);
    assert_eq!(again(&w, &mut kept, &10).unwrap().id, was);
    w.rows.insert(0, Rows { all: vec![2, 1], in_view: vec![1, 2] });
    assert_ne!(again(&w, &mut kept, &10).unwrap().id, was);
}

/// A folder is a button that opens it. The same rows then show what is in it, the first where the folder was.
#[test]
fn a_pressed_name_excuses_no_other_file_in_its_place() {
    for kind in ["", "PDF"] {
        let mut w = Fake::default();
        w.has(0, "AXTable", "Files", "", &[1]);
        w.rows.insert(0, Rows { all: vec![1], in_view: vec![1] });
        w.has(1, "AXRow", "", "", &[10, 11, 12]);
        w.has(10, "AXButton", "Old", "", &[]);
        w.has(11, "AXButton", "Delete", "", &[]);
        w.has(12, "AXStaticText", "", kind, &[]);
        let mut kept = Kept::new();
        w.read(&mut kept, Scope::Whole);
        let olds = number(&mut kept, 11);
        w.all.get_mut(&10).unwrap().label = "Contract".into();
        let now = again(&w, &mut kept, &11).unwrap();
        assert_ne!(now.id, olds, "{kind:?}: the number of the old folder's Delete is the contract's now");
    }
}

/// What such a picture says: that it failed to tell what it is called.
const FAILS: Unread = Unread { name: true, value: false, fails: true, address: false, inside: false };

/// In a window for files the picture beside a name says nothing at all. The row is the same as long as its file is.
#[test]
fn a_row_with_a_silent_picture_is_known_by_its_file() {
    for (file, now, same) in [
        (Some("/made-up/proof.txt"), Some("/made-up/proof.txt"), true),
        (Some("/made-up/proof.txt"), Some("/made-up/real/proof.txt"), false),
        (Some("/made-up/proof.txt"), None, false),
        (None, None, false),
    ] {
        for page in [false, true] {
            let mut w = Fake::default();
            w.has(0, "AXWindow", "Files", "", &[5]);
            if page {
                w.has(5, "AXWebArea", "", "", &[6]).address = "file:///made-up/index.html".into();
            }
            let table = if page { 6 } else { 5 };
            w.has(table, "AXTable", "Files", "", &[1]);
            w.rows.insert(table, Rows { all: vec![1], in_view: vec![1] });
            w.has(1, "AXRow", "", "", &[10, 11]);
            w.has(10, "AXImage", "", "", &[]).unread = FAILS;
            w.has(11, "AXStaticText", "", "proof.txt", &[]);
            w.files.extend(file.map(|file| (1, file.to_owned())));
            let mut kept = Kept::new();
            w.read(&mut kept, Scope::Whole);
            let was = number(&mut kept, 1);
            w.files.clear();
            w.files.extend(now.map(|file| (1, file.to_owned())));
            let is = again(&w, &mut kept, &1).map(|c| c.id == was);
            assert_eq!(is, Ok(same && !page), "{file:?}, then {now:?}, on a page: {page}");
        }
    }
}

/// Only a picture may never say what it is called. What is lost, late or without its words may say something else the next time.
#[test]
fn any_other_part_that_says_nothing_leaves_its_row_unknown() {
    let late = Unread { fails: false, ..FAILS };
    for (role, says, lost) in [
        ("AXImage", FAILS, None),
        ("AXImage", late, None),
        ("AXStaticText", FAILS, None),
        ("AXButton", FAILS, None),
        ("AXImage", FAILS, Some(Lost::Unclear)),
        ("AXImage", FAILS, Some(Lost::Late)),
    ] {
        let mut w = Fake::default();
        w.has(0, "AXTable", "Files", "", &[1]);
        w.rows.insert(0, Rows { all: vec![1], in_view: vec![1] });
        w.has(1, "AXRow", "", "", &[10, 11]);
        w.has(10, role, "", "", &[]).unread = says;
        w.has(11, "AXStaticText", "", "proof.txt", &[]);
        w.files.insert(1, "/made-up/proof.txt".into());
        let mut kept = Kept::new();
        w.read(&mut kept, Scope::Whole);
        let was = number(&mut kept, 1);
        w.lost.extend(lost.map(|lost| (10, lost)));
        let is = again(&w, &mut kept, &1).map(|c| c.id == was);
        assert_eq!(
            is.unwrap_or(false),
            role == "AXImage" && says.fails && lost.is_none(),
            "{role} {says:?} {lost:?}"
        );
    }
}

/// Among search results a file can be there twice. Its name tells no more then, unless something else does.
#[test]
fn two_rows_of_one_file_are_not_known_by_it() {
    for (second, same) in [("/made-up/proof.txt", false), ("/made-up/real/proof.txt", true)] {
        let mut w = Fake::default();
        w.has(0, "AXTable", "Files", "", &[1, 2]);
        w.rows.insert(0, Rows { all: vec![1, 2], in_view: vec![1, 2] });
        for (row, file) in [(1, "/made-up/proof.txt"), (2, second)] {
            w.has(row, "AXRow", "", "", &[row * 10, row * 10 + 1]);
            w.has(row * 10, "AXImage", "", "", &[]).unread = FAILS;
            w.has(row * 10 + 1, "AXStaticText", "", "proof.txt", &[]);
            w.files.insert(row, file.into());
        }
        let mut kept = Kept::new();
        w.read(&mut kept, Scope::Whole);
        for row in [1, 2] {
            let was = number(&mut kept, row);
            let is = again(&w, &mut kept, &row).map(|c| c.id == was);
            assert_eq!(is.unwrap_or(false), same, "{row} beside {second}");
        }
        // Once the other is gone it says whose row it is.
        w.has(0, "AXTable", "Files", "", &[2]);
        w.rows.insert(0, Rows { all: vec![2], in_view: vec![2] });
        (0..3).for_each(|_| drop(w.read(&mut kept, Scope::Whole)));
        let was = number(&mut kept, 2);
        assert_eq!(again(&w, &mut kept, &2).map(|c| c.id), Ok(was), "{second}");
    }
}

#[test]
fn a_long_table_says_which_rows_these_are() {
    let mut w = Fake::default();
    w.has(0, "AXTable", "Log", "", &[]);
    w.rows.insert(0, Rows { all: (1..=1000).collect(), in_view: (500..520).collect() });
    for n in 1..=1000 {
        w.has(n, "AXRow", &format!("Row {n}"), "", &[]);
    }
    let all = w.read(&mut Kept::new(), Scope::Whole);
    assert_eq!(all[0].value, "table of 1000 rows; these are 500 to 799");
    assert_eq!(all.len(), 302);
    assert_ne!(all[0].id, all[1].id, "what we say about the table isn't the table");
}

/// Which of an app's windows is one for files has to be known, or nothing of the read is told. Asked only after the rows out of view, it
/// often had no time left to say so (run 52584617311).
#[test]
fn windows_are_asked_what_they_are_right_before_the_rows_out_of_view_and_only_then() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "People", "", &[1, 8, 9]);
    w.has(1, "AXTable", "All", "", &[]);
    for n in 2..=4 {
        w.has(n, "AXRow", &format!("Row {n}"), "", &[]);
    }
    w.has(8, "AXSheet", "Save", "", &[]);
    // A page can draw a dialog of its own, which is none of the app's.
    w.has(9, "AXWebArea", "", "", &[10]).address = "https://shop.example.com/".into();
    w.has(10, "AXGroup/AXApplicationDialog", "Ask", "", &[]);
    let mut read = |in_view: Vec<u32>, time| {
        w.rows.insert(1, Rows { all: vec![2, 3, 4], in_view });
        w.asked.set(0);
        w.time.set(time);
        w.met.borrow_mut().clear();
        let read = super::super::read(&w, &mut Kept::new(), &[0], Scope::Whole);
        (read.map(|(_, cut, _)| cut), w.met.borrow().clone())
    };
    // The window, the table, its row in view, the sheet, the page and its dialog. Then there is no time for a row.
    assert_eq!(read(vec![2], Some(6)), (Ok(true), vec![(0, 6), (8, 6)]));
    assert_eq!(read(vec![2, 3, 4], None), (Ok(false), vec![]), "no row was put off");
    // Rows that are told as they were read before take no time.
    w.rows.insert(1, Rows { all: vec![2, 3, 4], in_view: vec![2] });
    let mut kept = Kept::new();
    for (scope, met) in [(Scope::Whole, 2), (Scope::Visible, 0), (Scope::Whole, 2)] {
        w.met.borrow_mut().clear();
        super::super::read(&w, &mut kept, &[0], scope).unwrap();
        assert_eq!(w.met.borrow().len(), met, "{scope:?}");
    }
}
