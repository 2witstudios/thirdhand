use engine::place::Place;

use super::*;

/// From the inside out: what has the cursor, what that is in, and its window, as `role:what more is known`.
fn around(all: &str) -> Vec<Around> {
    let one = |told: &str| {
        let (role, more) = told.split_once(':').unwrap_or((told, ""));
        let subrole = match more {
            "search" => "AXSearchField",
            "ordinary" => "AXStandardWindow",
            "dialog" => "AXDialog",
            _ => "",
        };
        let id = match more {
            "renames" => "ShrinkToFit Text Field",
            "saved" => "saveAsNameTextField",
            "other" => "Name Field",
            "open" => "open-panel",
            "save" => "save-panel",
            _ => "",
        };
        let holds = more == "holds";
        let subrole = if holds { "AXStandardWindow" } else { subrole };
        Around { role: format!("AX{role}"), subrole: subrole.into(), id: id.into(), holds }
    };
    all.split_whitespace().map(one).collect()
}

#[test]
fn a_key_goes_only_to_what_is_known_to_be_no_name_of_a_file() {
    let sent =
        [Sent::Text, Sent::Key(Stays::Moves), Sent::Key(Stays::Types), Sent::Key(Stays::Takes), Sent::Other];
    let (none, all) = ([false; 5], [true; 5]);
    let (list, search) = ([true, true, true, false, false], [true, true, true, true, false]);
    for (told, goes) in [
        ("Outline ScrollArea Sheet:open Window:ordinary Application", list),
        ("List Browser Sheet:save Window:ordinary Application", list),
        ("TextField:search Sheet:open Window:ordinary Application", search),
        ("TextField:search Window:open Application", search),
        ("Button Sheet:open Window:ordinary", [false, true, false, false, false]),
        // The new file's own name is theirs to be asked about.
        ("TextField:saved Sheet:save Window:ordinary Application", all),
        ("TextField:saved Sheet:open Window:ordinary Application", none),
        // A file's name, by any sign of it.
        ("TextField Row Outline Sheet:save Window:ordinary", none),
        ("TextField:saved Cell Outline Sheet:save Window:ordinary", none),
        ("TextField List Sheet:open Window:ordinary", none),
        ("TextArea Group Sheet:open", none),
        // One that nobody knows.
        ("TextField Sheet:open Window:ordinary Application", none),
        ("TextField:other Sheet:save Window:ordinary Application", none),
        ("PopUpButton Sheet:open Window:ordinary", none),
        // What "Rename" brings up, one like it by another name, and one by none.
        ("TextField:renames Window Application", none),
        ("TextField:renames Window:ordinary Application", none),
        ("TextField:other Window Application", none),
        ("TextField Window Application", none),
        ("TextField Window:dialog Application", none),
        // Asks whether to replace a file.
        ("Button Sheet Sheet:save Window:ordinary", none),
        // An ordinary window beside it.
        ("TextField Group Window:ordinary Application", all),
        ("TextField Group Application", none),
        ("TextField Group Window:holds Application", none),
        // One that is a window of its own hangs on the app, and not on each of its windows.
        ("TextField Group Window:ordinary Application:holds", all),
        // Saved from over the sheet that prints.
        ("TextField Sheet:save Sheet Window:holds Application", none),
        ("TextField Sheet Window:holds Application", none),
        ("", none),
    ] {
        let does = sent.map(|sent| refused(&around(told), sent).is_none());
        assert_eq!(does, goes, "{told}");
    }
}

/// Another field takes the cursor from it, and the name could be taken half written.
#[test]
fn the_cursor_is_taken_from_no_name_of_a_file() {
    for told in [
        "TextField:renames Window Application",
        "TextField Row Outline Sheet:save Window:ordinary",
        "TextField:saved Cell Outline Sheet:open Window:ordinary",
    ] {
        assert!(is_a_name(&around(told)), "{told}");
    }
    for told in [
        "Outline ScrollArea Sheet:open Window:ordinary Application",
        "TextField:search Sheet:open Window:ordinary Application",
        // The new file's own.
        "TextField:saved Sheet:save Window:ordinary Application",
        "Button Sheet:open Window:ordinary",
        // A table of the app's, beside such a window.
        "TextField Row Outline Window:holds Application",
        "Window:holds Application",
        "",
    ] {
        assert!(!is_a_name(&around(told)), "{told}");
    }
}

/// By the button alone: that is asked about with the file's name. A double click is judged by the engine, which asks.
fn opens_from_the_list(key: &str) {
    let sent = Sent::by(&Chord::parse(key).unwrap());
    for panel in ["open", "save"] {
        for list in ["Outline", "Table", "List", "Browser", "TextField:search"] {
            let all = around(&format!("{list} ScrollArea Sheet:{panel} Window:ordinary Application"));
            assert_eq!(refused(&all, sent), Some(KEYS), "{key}, {list} in a window to {panel}");
        }
    }
}

#[test]
fn return_opens_no_file_from_the_list() {
    opens_from_the_list("return");
}

#[test]
fn cmd_o_opens_no_file_from_the_list() {
    opens_from_the_list("cmd+o");
}

#[test]
fn cmd_down_opens_no_file_from_the_list() {
    opens_from_the_list("cmd+down");
}

#[test]
fn a_cursor_in_such_a_window_tells_of_it_though_the_app_does_not() {
    for told in ["TextField Sheet:save Sheet Window", "Outline Sheet:open Window", "TextField:renames Window"]
    {
        assert!(within(&around(told), true), "{told}");
    }
    assert!(!within(&around("TextField:renames Window"), false), "Finder's own, and a page's");
    assert!(!within(&around("TextField Group Sheet Window:ordinary"), true), "another dialog");
}

/// Two windows. On the second a sheet, 20, with a button, 21, and another sheet on it, 200, which is one of these.
#[test]
fn a_window_is_found_on_a_sheet_and_one_that_answers_late_may_be_one() {
    let windows = || Ok(vec![1, 2]);
    let inside = |w: &i32| match w {
        2 => Ok(vec![20, 21]),
        20 => Ok(vec![200]),
        21 => panic!("a button is not looked into"),
        _ => Err(Lost::Nothing),
    };
    let what = |w: &i32| Ok((*w != 21, *w == 200));
    assert_eq!(there(windows(), inside, what), Ok(vec![200]));
    assert_eq!(there(windows(), inside, |w| Ok((*w != 21, *w == 20))), Ok(vec![20]));
    assert_eq!(there(Err(Lost::Nothing), inside, what), Ok(vec![]), "an app without windows");
    for lost in [Lost::Late, Lost::Refused, Lost::Gone, Lost::Unclear] {
        assert!(there(Err(lost), inside, what).is_err(), "{lost:?}");
    }
    for lost in [Lost::Late, Lost::Refused] {
        assert!(there(windows(), |w| if *w == 20 { Err(lost) } else { inside(w) }, what).is_err());
        assert!(there(windows(), inside, |w| if *w == 200 { Err(lost) } else { what(w) }).is_err());
    }
    // What closes meanwhile brings no window.
    assert_eq!(there(windows(), |_| Err(Lost::Gone), |_| Err(Lost::Gone)), Ok(vec![]));
    assert!(there(Ok(vec![1]), |_| Ok(vec![1]), |_| Ok((true, false))).is_err(), "without an end");
}

/// The app is 1, its windows 2 and 3. On 2 is a sheet, 20, and on that a window for files, 200.
#[test]
fn a_window_over_a_sheet_hangs_on_the_window_below_too() {
    let on = |w: &i32| match w {
        200 => Some((20, false)),
        20 => Some((2, true)),
        3 => Some((1, true)),
        _ => None,
    };
    assert_eq!(below(&[200], on), Some(vec![20, 2]), "and not on the window beside it");
    assert_eq!(below(&[3], on), Some(vec![1]), "one that is a window of its own");
    assert_eq!(below(&[200, 4], on), None, "one can't say");
    assert_eq!(below(&[4], |_| Some((4, false))), None, "without an end");
    assert_eq!(below(&[], on), Some(vec![]));
}

/// Each with how deep it is, and what macOS calls it.
const WINDOW: [(u8, Role, &str); 21] = [
    (0, Role::Window, ""),
    (1, Role::Field, ""),
    (1, Role::Window, "panel"),
    (2, Role::Row, ""),
    (3, Role::Field, ""),
    (3, Role::Disclosure, ""),
    (2, Role::Text, ""),
    (2, Role::Field, "search"),
    (2, Role::Field, "saveAsNameTextField"),
    (2, Role::Field, "TagsField"),
    (2, Role::Popup, ""),
    (2, Role::Checkbox, ""),
    (2, Role::Image, ""),
    (2, Role::Button, "OKButton"),
    (2, Role::Button, "CancelButton"),
    (2, Role::Button, "NewFolderButton"),
    (2, Role::Dialog, ""),
    (3, Role::Button, "Replace"),
    (3, Role::Field, "folder"),
    (1, Role::MenuItem, ""),
    (1, Role::Field, "ShrinkToFit Text Field"),
];

#[test]
fn what_is_not_known_in_a_window_for_files_is_withheld() {
    let mut all: Vec<Control> = Vec::new();
    for (i, (depth, role, _)) in WINDOW.into_iter().enumerate() {
        all.push(Control { id: Id(i as u64), role, depth, ..Control::default() });
    }
    // A page has menus and fields of its own.
    for role in [Role::MenuItem, Role::Field] {
        let place = Place::page("https://example.com/", None);
        all.push(Control { id: Id(99), role, depth: 1, place, ..Control::default() });
    }
    let mut of = |panel: &str| {
        let about = |c: &Control| {
            let (_, _, id) = *WINDOW.get(c.id.0 as usize).expect("nothing is asked of a page");
            let subrole = if id == "search" { "AXSearchField" } else { "" };
            Ok([String::new(), subrole.into(), if id == "panel" { panel } else { id }.into()])
        };
        let found = withheld(&mut all, about).expect("nothing is late");
        assert!(found.iter().all(|(_, why)| *why == WHY));
        found.into_iter().map(|(id, _)| id.0).collect::<Vec<_>>()
    };
    assert_eq!(of(""), [0; 0], "another dialog of an app");
    assert_eq!(of("open-panel"), [4, 8, 9, 10, 11, 12, 15, 17, 18, 19, 20]);
    assert_eq!(of("save-panel"), [4, 9, 12, 15, 18, 19, 20]);
    assert_eq!([all[0].role, all[2].role], [Role::Window, Role::Dialog], "what kind it is said to be");
    // Safari's column view has parts that don't say what they are, and was not read at all for one of them.
    let one = |late: u64| {
        move |c: &Control| match WINDOW[c.id.0 as usize] {
            _ if c.id.0 == late => Err(Lost::Unclear),
            (.., id) => Ok([String::new(), String::new(), if id == "panel" { OPENS } else { id }.into()]),
        }
    };
    // The button that opens, and the field that a menu brings up.
    for part in [13, 20] {
        let found = withheld(&mut all, one(part)).expect("a part that can't say costs nobody the rest");
        assert!(found.iter().any(|(id, _)| id.0 == part), "and isn't used: {part}");
    }
    assert_eq!(withheld(&mut all, one(2)), Err(Lost::Late), "a window that can't say may be such a window");
    assert_eq!(
        withheld(&mut all, |_| Err(Lost::Late)),
        Err(Lost::Late),
        "one that can't say may be such a window"
    );
}

#[test]
fn a_name_that_is_told_as_a_row_is_used_and_one_that_stays_a_field_is_not() {
    let one = |id, role| Control { id: Id(id), role, ..Control::default() };
    let controls = [one(1, Role::Dialog), one(2, Role::Row), one(3, Role::Field)];
    let left = but_rows(vec![(Id(2), WHY), (Id(3), WHY)], &controls);
    assert_eq!(left, [(Id(3), WHY)]);
}
