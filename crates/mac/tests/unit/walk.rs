use std::cell::Cell;

use super::*;

#[path = "unread.rs"]
mod unread;

/// A window that isn't real: what stands at each number, and what is in it.
#[derive(Default)]
pub(super) struct Fake {
    pub(super) all: HashMap<u32, Facts<u32>>,
    rows: HashMap<u32, Rows<u32>>,
    pub(super) lost: HashMap<u32, Lost>,
    asked: Cell<usize>,
    /// What was asked for whole.
    whole: std::cell::RefCell<Vec<u32>>,
    /// How many answers there is time for, if that is few.
    time: Cell<Option<usize>>,
}

impl Tree for Fake {
    type El = u32;
    fn facts(&self, el: &u32) -> Result<Facts<u32>, Lost> {
        self.asked.set(self.asked.get() + 1);
        if self.time.get().is_some_and(|most| self.asked.get() > most) {
            return Err(Lost::Late);
        }
        self.lost.get(el).map_or_else(|| Ok(self.all[el].clone()), |l| Err(*l))
    }
    fn rows(&self, el: &u32) -> Result<Rows<u32>, Lost> {
        self.rows.get(el).cloned().ok_or(Lost::Nothing)
    }
    fn ahead(&self, el: &u32, _: bool) {
        self.whole.borrow_mut().push(*el);
    }
    fn parent(&self, el: &u32) -> Result<u32, Lost> {
        self.all.iter().find(|(_, f)| f.children.contains(el)).map(|(n, _)| *n).ok_or(Lost::Nothing)
    }
}

impl Fake {
    /// Adds something: `AXButton/AXCloseButton`, its name, its value, and what is in it.
    pub(super) fn has(
        &mut self,
        n: u32,
        role: &str,
        label: &str,
        value: &str,
        children: &[u32],
    ) -> &mut Facts<u32> {
        let (role, subrole) = role.split_once('/').unwrap_or((role, ""));
        let children = children.to_vec();
        let facts = Facts {
            role: role.into(),
            subrole: subrole.into(),
            label: label.into(),
            value: value.into(),
            children,
            ..Facts::default()
        };
        self.all.insert(n, facts);
        self.all.get_mut(&n).unwrap()
    }

    pub(super) fn read(&self, kept: &mut Kept<u32>, scope: Scope) -> Vec<Control> {
        read(self, kept, &[0], scope).unwrap().0
    }

    fn lines(&self) -> Vec<String> {
        let all = self.read(&mut Kept::new(), Scope::Whole);
        all.iter().map(|c| format!("{}{}", " ".repeat(c.depth.into()), c.line())).collect()
    }
}

#[test]
fn a_form_reads_from_top_to_bottom() {
    let mut w = Fake::default();
    w.has(0, "AXWindow/AXStandardWindow", "Form", "", &[1, 2, 3, 4, 5, 6, 7, 8]);
    w.has(1, "AXButton/AXZoomButton", "", "", &[]);
    w.has(2, "AXTextField", "Name", "Ada", &[]);
    w.has(3, "AXCheckBox", "News", "1", &[]);
    w.has(4, "AXCheckBox/AXSwitch", "Loud", "0", &[]);
    w.has(5, "AXGroup", "", "", &[9]);
    w.has(6, "AXButton", "Go", "", &[]).disabled = true;
    w.has(7, "AXRadioButton/AXTabButton", "All", "1", &[]);
    w.has(8, "AXButton/AXCloseButton", "", "", &[]);
    w.has(9, "AXStaticText", "", "Ready", &[]);
    let want = [
        "window \"Form\"",
        " textfield \"Name\" = \"Ada\"",
        " checkbox \"News\" on",
        " switch \"Loud\" off",
        " text \"Ready\"",
        " button \"Go\" disabled",
        " tab \"All\" selected",
        " button \"close window\"",
    ];
    assert_eq!(w.lines(), want);
}

#[test]
fn a_dialog_is_told_without_a_name_and_names_nothing() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Mail", "", &[1, 5, 8]);
    w.has(1, "AXButton", "Move to", "", &[2]);
    w.has(2, "AXPopover", "", "", &[3, 4]);
    w.has(3, "AXStaticText", "", "Move to", &[]);
    w.has(4, "AXRow", "Trash", "", &[]);
    // A button without a name isn't called by what its popover says.
    w.has(5, "AXButton", "", "", &[6, 2]);
    w.has(6, "AXStaticText", "", "File", &[]);
    w.has(8, "AXGroup/AXApplicationDialog", "Ask", "", &[]);
    let popover = ["  dialog", "   text \"Move to\"", "   row \"Trash\""];
    let mut want = vec![r#"window "Mail""#, r#" button "Move to""#];
    want.extend(popover);
    want.push(r#" button "File""#);
    want.extend(popover);
    want.push(r#" dialog "Ask""#);
    assert_eq!(w.lines(), want);
}

#[test]
fn a_secret_is_never_read_nor_guessed_at() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "", "", &[1, 2, 3]);
    w.has(1, "AXTextField/AXSecureTextField", "Secret", "hunter2", &[]);
    // It couldn't say whether it is one.
    w.has(2, "AXTextField", "Other", "hunter2", &[]).unclear = true;
    // A row with one in it doesn't take its name from it.
    w.has(3, "AXRow", "", "", &[1]);
    let all = w.read(&mut Kept::new(), Scope::Whole);
    assert!(!format!("{all:?}").contains("hunter2"));
    assert!(all.iter().filter(|c| c.role == Role::Field).all(|c| c.secure));
}

#[test]
fn a_row_is_named_by_its_words_and_says_them_once() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "", "", &[1]);
    w.has(1, "AXTable", "", "", &[]);
    w.rows.insert(1, Rows { all: vec![2], in_view: vec![2] });
    w.has(2, "AXRow", "", "", &[3, 4]).selected = true;
    w.has(3, "AXStaticText", "", "Ada", &[]);
    w.has(4, "AXStaticText", "", "Berlin", &[]);
    assert_eq!(w.lines(), ["row \"Ada · Berlin\" selected"]);
}

#[test]
fn rows_out_of_view_stay_as_they_were_between_steps() {
    let mut w = Fake::default();
    w.has(0, "AXTable", "People", "", &[]);
    w.rows.insert(0, Rows { all: (1..=3).collect(), in_view: vec![1] });
    for n in 1..=3 {
        w.has(n, "AXRow", &format!("Row {n}"), "", &[]);
    }
    let mut kept = Kept::new();
    let first = w.read(&mut kept, Scope::Whole);
    for n in 1..=3 {
        w.has(n, "AXRow", &format!("New {n}"), "", &[]);
    }
    w.asked.set(0);
    let words = |all: &[Control]| all.iter().skip(1).map(|c| c.label.clone()).collect::<Vec<_>>();
    let second = w.read(&mut kept, Scope::Visible);
    assert_eq!(words(&second), ["New 1", "Row 2", "Row 3"]);
    assert_eq!(w.asked.get(), 2, "the table and the row in view");
    let third = w.read(&mut kept, Scope::Whole);
    assert_eq!(words(&third), ["New 1", "New 2", "New 3"]);
    let ids = |all: &[Control]| all.iter().map(|c| c.id).collect::<Vec<_>>();
    assert_eq!(ids(&first)[2..], ids(&second)[2..], "those that weren't looked at");
    // A row that says something else is another row, and an old number means nothing any more.
    assert!(ids(&first)[1..].iter().all(|id| !ids(&third).contains(id) && kept.el(*id).is_none()));
    assert_eq!(ids(&third), ids(&w.read(&mut kept, Scope::Whole)));
}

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

#[test]
fn what_is_in_view_comes_first_and_the_rest_as_far_as_the_time_goes() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "", "", &[1, 9]);
    w.has(1, "AXTable", "People", "", &[]);
    w.rows.insert(1, Rows { all: (2..=5).collect(), in_view: vec![3] });
    for n in 2..=5 {
        w.has(n, "AXRow", &format!("Row {n}"), "", &[]);
    }
    w.has(9, "AXButton", "Go", "", &[]);
    let mut kept = Kept::new();
    let mut read = |w: &Fake, time| {
        w.asked.set(0);
        w.time.set(time);
        let (all, cut, _) = super::read(w, &mut kept, &[0], Scope::Whole).unwrap();
        (all.iter().skip(1).map(|c| c.words().to_owned()).collect::<Vec<_>>(), cut)
    };
    // The window, the table, the row in view and the button; then one more row.
    let short = ["Row 2", "Row 3", "the app was too slow: 2 rows out of view not shown", "Go"];
    assert_eq!(read(&w, Some(5)), (short.map(String::from).to_vec(), true));
    let whole = ["Row 2", "Row 3", "Row 4", "Row 5", "Go"];
    assert_eq!(read(&w, None), (whole.map(String::from).to_vec(), false));
    w.has(4, "AXRow", "New 4", "", &[]);
    let (again, cut) = read(&w, Some(5));
    assert_eq!(again[2..5], ["Row 4", "Row 5", "the app was too slow: 2 rows out of view as last read"]);
    assert!(cut);
    assert_eq!(super::read(&w, &mut kept, &[0], Scope::Whole), Err(Lost::Late), "nothing in view was read");
}

#[test]
fn only_what_was_small_is_asked_for_whole() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Form", "", &[1]);
    w.has(1, "AXTable", "People", "", &[]);
    w.rows.insert(1, Rows { all: vec![2, 3], in_view: vec![2, 3] });
    w.has(2, "AXRow", "Row 2", "", &[]);
    w.has(3, "AXRow", "Row 3", "", &[]);
    let mut kept = Kept::new();
    let mut whole = |w: &Fake| {
        w.whole.take();
        w.read(&mut kept, Scope::Whole);
        w.whole.take()
    };
    assert!(whole(&w).is_empty(), "nothing is known of it yet");
    assert_eq!(whole(&w), [0]);
    w.rows.insert(1, Rows { all: vec![2, 3], in_view: vec![2] });
    assert_eq!(whole(&w), [0, 3], "it had no rows out of view the last time");
    assert_eq!(whole(&w), [3], "now it has one, which is asked for by itself");
    let many: Vec<u32> = (10..10 + SMALL as u32).collect();
    w.has(0, "AXWindow", "Form", "", &many);
    for n in many {
        w.has(n, "AXButton", "Go", "", &[]);
    }
    assert!(whole(&w).is_empty());
    assert!(whole(&w).is_empty(), "it is too large");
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

#[test]
fn options_show_only_while_they_are_asked_for() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "", "", &[1, 4]);
    w.has(1, "AXPopUpButton", "Plan", "Free", &[2]);
    w.has(2, "AXMenu", "", "", &[3]);
    w.has(3, "AXMenuItem", "Team", "", &[]);
    w.has(4, "AXPopUpButton", "Size", "Small", &[5]);
    w.has(5, "AXMenu", "", "", &[6]);
    w.has(6, "AXMenuItem", "Large", "", &[]);
    let mut kept = Kept::new();
    let shut = w.read(&mut kept, Scope::Whole);
    assert_eq!(shut.len(), 2);
    kept.unfolded = Some(shut[0].id);
    let all = w.read(&mut kept, Scope::Whole);
    let team = all.iter().find(|c| c.label == "Team").unwrap();
    assert_eq!((team.role, team.of), (Role::Option, Some(all[0].id)));
    assert!(!all.iter().any(|c| c.label == "Large"), "the other's stay shut");
}

#[test]
fn a_page_calls_its_options_text() {
    let mut w = Fake::default();
    w.has(0, "AXWebArea", "Shop", "", &[1, 3]).address = "https://shop.example.com/".into();
    w.has(1, "AXList", "", "", &[2]);
    w.has(2, "AXStaticText", "", "Red", &[]);
    w.has(3, "AXHeading", "Colours", "2", &[4]);
    w.has(4, "AXStaticText", "", "Colours", &[]);
    assert_eq!(w.lines(), ["page \"Shop\" on shop.example.com", " option \"Red\"", " heading \"Colours\""]);
    assert!(w.read(&mut Kept::new(), Scope::Whole).iter().all(|c| c.place.is_page()));
}

#[test]
fn only_a_list_to_choose_from_has_options() {
    let mut w = Fake::default();
    w.has(0, "AXWebArea", "Shop", "", &[1, 5, 8]).address = "https://shop.example.com/".into();
    // One that draws only a part of itself has them in a box as high as the whole.
    w.has(1, "AXList", "Region", "", &[2]);
    w.has(2, "AXGroup", "", "", &[3]);
    w.has(3, "AXStaticText", "", "North", &[4]);
    w.has(4, "AXStaticText", "", "far", &[]);
    w.has(5, "AXList", "", "", &[6]).subrole = "AXContentList".into();
    w.has(6, "AXGroup", "", "", &[7]);
    w.has(7, "AXStaticText", "", "Plain", &[]);
    w.has(8, "AXList", "", "", &[9]).unclear = true;
    w.has(9, "AXStaticText", "", "Unsure", &[]);
    let options = |c: &Control| (c.role == Role::Option).then(|| c.words().to_owned());
    let all = w.read(&mut Kept::new(), Scope::Whole);
    assert_eq!(all.iter().filter_map(options).collect::<Vec<_>>(), ["North"]);
}

#[test]
fn one_thing_gone_leaves_the_rest_and_no_time_left_ends_it() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Form", "", &[1, 2]);
    w.has(2, "AXButton", "Go", "", &[]);
    w.lost.insert(1, Lost::Gone);
    assert_eq!(w.lines(), ["window \"Form\"", " button \"Go\""]);
    // Nor does a window look empty because macOS took its leave back in between.
    for lost in [Lost::Late, Lost::Refused] {
        w.lost.insert(1, lost);
        assert_eq!(read(&w, &mut Kept::new(), &[0], Scope::Whole), Err(lost));
    }
}

#[test]
fn numbers_of_what_is_gone_are_not_kept_for_ever() {
    let mut kept = Kept::new();
    for round in 0..50 {
        let mut w = Fake::default();
        let new: Vec<u32> = (1..=100).map(|n| round * 100 + n).collect();
        w.has(0, "AXWindow", "Form", "", &new);
        for n in new {
            w.has(n, "AXButton", "Go", "", &[]);
        }
        w.read(&mut kept, Scope::Whole);
        assert!(kept.known() <= 1400, "{} after {round}", kept.known());
    }
}

#[test]
fn a_control_is_on_the_website_of_the_page_it_is_in() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Shop", "", &[1, 2]);
    w.has(1, "AXTextField", "Address", "https://bank.example.com/", &[]);
    w.has(2, "AXWebArea", "Shop", "", &[3, 4, 6]).address = "https://shop.example.com/cart?key=1".into();
    w.has(3, "AXButton", "Buy", "", &[]);
    w.has(4, "AXWebArea", "Pay", "", &[5]).address = "https://pay.example.net/".into();
    w.has(5, "AXButton", "Pay now", "", &[]);
    w.has(6, "AXWebArea", "Blank", "", &[7]);
    w.has(7, "AXButton", "Go", "", &[]);
    let all = w.read(&mut Kept::new(), Scope::Whole);
    let on = |name| all.iter().find(|c| c.label == name).unwrap().place.told();
    assert_eq!(on("Address"), None, "what was typed there says nothing");
    assert_eq!(on("Buy").as_deref(), Some("on shop.example.com"));
    assert_eq!(on("Pay now").as_deref(), Some("on pay.example.net, in shop.example.com"));
    assert_eq!(on("Go").as_deref(), Some("on a website that can't be told, in shop.example.com"));
}

#[test]
fn a_shut_list_on_a_page_shows_no_options() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Shop", "", &[1]);
    w.has(1, "AXWebArea", "", "", &[2]).address = "https://shop.example.com/".into();
    w.has(2, "AXPopUpButton", "Plan", "Free", &[3]);
    w.has(3, "AXMenuItem", "Free", "", &[]);
    let mut kept = Kept::new();
    let roles = |all: Vec<Control>| all.iter().map(|c| c.role).collect::<Vec<_>>();
    assert!(!roles(w.read(&mut kept, Scope::Whole)).contains(&Role::Option));
    kept.unfolded = Some(kept.id(&2, false));
    assert!(roles(w.read(&mut kept, Scope::Whole)).contains(&Role::Option));
}
