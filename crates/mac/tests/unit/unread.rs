//! What couldn't be read, and where links lead.

use engine::place::Site;

use super::*;

#[test]
fn what_could_not_be_read_is_told_without_words_and_what_is_empty_is_not() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Shop", "", &[1, 2, 3, 4, 5, 7, 8]);
    w.has(1, "AXStaticText", "", "", &[]);
    w.has(2, "AXStaticText", "", "", &[]).unread.value = true;
    // It has a name of another sort, which says nothing of what it couldn't tell.
    w.has(3, "AXStaticText", "note", "", &[]).unread.value = true;
    w.has(4, "AXHeading", "", "2", &[]).unread.name = true;
    // The words in it aren't the name that it has.
    w.has(5, "AXButton", "", "", &[6]).unread.name = true;
    w.has(6, "AXStaticText", "", "Cancel", &[]);
    w.has(7, "AXGroup", "", "", &[]).unread.inside = true;
    w.has(8, "AXStaticText", "", "", &[]);
    w.lost.insert(8, Lost::Unclear);
    let want =
        ["window \"Shop\"", " text", " text", " heading", " button", "  text \"Cancel\"", " text", " text"];
    assert_eq!(w.lines(), want);
    // One that went away isn't there to be read.
    w.lost.insert(8, Lost::Gone);
    assert_eq!(w.lines(), want[..7]);
}

#[test]
fn a_row_named_by_its_words_keeps_what_could_not_be_read() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "List", "", &[1]);
    w.has(1, "AXRow", "", "", &[2, 3]);
    w.has(2, "AXStaticText", "", "Ada", &[]);
    w.has(3, "AXStaticText", "", "", &[]).unread.value = true;
    assert_eq!(w.lines(), ["window \"List\"", " row \"Ada\"", "  text"]);
}

#[test]
fn a_link_says_whose_page_it_leads_to() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Shop", "", &[1, 8]);
    w.has(1, "AXWebArea", "", "", &[2, 3, 4, 5, 6]).address = "https://shop.example.com/a?key=1".into();
    let links = [
        (2, "https://shop.example.com/b", Some("shop.example.com")),
        (3, "https://pay.example.net/", Some("pay.example.net")),
        (4, "https://shop.example.com/a?key=1#top", None),
        (5, "", None),
    ];
    for (n, address, _) in links {
        w.has(n, "AXLink", "Go", "", &[]).address = address.into();
    }
    w.has(6, "AXLink", "Go", "", &[]).unread.address = true;
    // Only a link leads somewhere: this is a picture's own address.
    w.has(8, "AXImage", "Logo", "", &[]).address = "https://pictures.example.com/".into();
    let all = w.read(&mut Kept::new(), Scope::Whole);
    let leads: Vec<_> = all.iter().filter(|c| c.role.acts()).map(|c| c.leads.clone()).collect();
    let host = |h: &str| Site::Host(h.into());
    let mut want: Vec<_> = links.iter().map(|(_, _, to)| to.map(host)).collect();
    want.extend([Some(Site::Untold), None]);
    assert_eq!(leads, want);
    assert!(!format!("{all:?}").contains("key"), "a whole address goes nowhere");
}

#[test]
fn what_is_too_deep_to_be_read_is_said() {
    let mut w = Fake::default();
    let deepest = u32::try_from(DEEPEST).unwrap();
    for deep in [deepest - 1, deepest] {
        w.has(0, "AXWindow", "Deep", "", &[1]);
        for n in 1..deep {
            w.has(n, "AXGroup", "", "", &[n + 1]);
        }
        w.has(deep, "AXStaticText", "", "Here", &[]);
        assert_eq!(read(&w, &mut Kept::new(), &[0], Scope::Whole).unwrap().1, deep == deepest);
    }
}

#[test]
fn a_page_or_a_frame_that_is_not_done_makes_the_view_loading() {
    for (n, loading) in [(1, true), (2, true), (3, false)] {
        let mut w = Fake::default();
        w.has(0, "AXWindow", "Shop", "", &[1]);
        w.has(1, "AXWebArea", "", "", &[2, 3]);
        w.has(2, "AXWebArea", "", "", &[]);
        w.has(3, "AXButton", "Buy", "", &[]);
        w.all.get_mut(&n).unwrap().loading = true;
        let (_, cut, says) = read(&w, &mut Kept::new(), &[0], Scope::Whole).unwrap();
        assert_eq!((cut, says), (false, loading), "{n}");
    }
}

#[test]
fn a_shut_list_tells_the_options_it_had_while_it_was_open() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Form", "", &[1, 9]);
    w.has(1, "AXPopUpButton", "Plan", "Free", &[]);
    // In nothing any more, once the list is shut.
    w.has(2, "AXMenuItem", "Free", "", &[]);
    w.has(3, "AXMenuItem", "Team", "", &[]);
    w.has(9, "AXButton", "Go", "", &[]);
    let mut kept = Kept::new();
    assert_eq!(w.read(&mut kept, Scope::Whole).len(), 3);
    let plan = kept.id(&1, false);
    (kept.unfolded, kept.held) = (Some(plan), vec![2, 3]);
    let all = w.read(&mut kept, Scope::Whole);
    let options: Vec<_> = all.iter().filter(|c| c.of == Some(plan)).collect();
    assert_eq!(
        options.iter().map(|c| (&*c.label, c.role)).collect::<Vec<_>>(),
        [("Free", Role::Option), ("Team", Role::Option)]
    );
    assert_eq!(all[4].label, "Go", "they stand where the list is");
    let team = options[1].clone();
    assert_eq!(again(&w, &mut kept, &3).unwrap(), team);
    // One that has another name by then isn't what was judged.
    w.all.get_mut(&3).unwrap().label = "Firm".into();
    assert_ne!(again(&w, &mut kept, &3).unwrap().label, team.label);
    // If the list tells its options itself, they are told once.
    w.has(1, "AXPopUpButton", "Plan", "Free", &[5]);
    w.has(5, "AXMenu", "", "", &[2, 3]);
    assert_eq!(w.read(&mut kept, Scope::Whole).iter().filter(|c| c.of == Some(plan)).count(), 2);
}
