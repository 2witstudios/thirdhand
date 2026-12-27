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
    w.all.get_mut(&21).unwrap().label = "Removing".into();
    kept.written = Some(13);
    w.all.get_mut(&13).unwrap().value = "called".into();
    assert_eq!(ids(&first), ids(&w.read(&mut kept, Scope::Whole)));
    // That holds for what we wrote, and once.
    w.all.get_mut(&13).unwrap().value = "Carl's".into();
    let note = number(&mut kept, 13);
    w.read(&mut kept, Scope::Whole);
    assert_eq!(kept.el(note), None);
}
