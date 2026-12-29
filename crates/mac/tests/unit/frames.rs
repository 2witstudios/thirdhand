use super::super::tests::Fake;
use super::super::{Kept, again};
use engine::hands::Scope;
use engine::place::Place;
use engine::view::Control;

/// A page with a button, and with a frame in it that says it is for looks only: a button in a group of its own.
fn framed(webkit: bool) -> Fake {
    let mut w = Fake::default();
    w.webkit = webkit;
    w.has(0, "AXWindow", "Shop", "", &[1]);
    w.has(1, "AXWebArea", "", "", &[2, 3]).address = "https://shop.example.com/".into();
    w.has(2, "AXButton", "Outer", "", &[]);
    w.has(3, "AXGroup", "", "", &[4, 5]);
    w.has(4, "AXButton", "Inner", "", &[]);
    w.has(5, "AXLink", "Leads", "", &[]).address = "https://bank.example.com/x".into();
    w
}

/// Where the text of the page begins that each of these is in.
fn marks(w: &mut Fake, all: &[(u32, u8)]) {
    for (el, mark) in all {
        w.all.get_mut(el).unwrap().begins = vec![*mark];
    }
}

fn told(all: &[Control], name: &str) -> String {
    all.iter().find(|c| c.label == name).unwrap().place.told().unwrap()
}

const OUTER: &str = "on shop.example.com";
const UNTOLD: &str = "on a website that can't be told, in shop.example.com";

/// Where they are in a read of everything, and the same for each just before it is used.
fn places(w: &Fake) -> [String; 2] {
    let mut kept = Kept::new();
    let all = w.read(&mut kept, Scope::Whole);
    for el in [2, 4, 5] {
        let id = kept.id(&el, false);
        let was = all.iter().find(|c| c.id == id).unwrap();
        assert_eq!(again(w, &mut kept, &el).unwrap().place, was.place, "{el}");
    }
    assert_eq!(told(&all, "Leads"), told(&all, "Inner"));
    ["Outer", "Inner"].map(|name| told(&all, name))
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
fn a_group_that_is_a_page_belongs_to_its_own_website() {
    let mut w = framed(false);
    assert_eq!(places(&w), [OUTER, OUTER], "a group without an address is none");
    for (address, is_page, inner) in [
        ("https://bank.example.com/", Some(true), "on bank.example.com, in shop.example.com"),
        // A picture with links in it.
        ("https://bank.example.com/", Some(false), OUTER),
        ("https://bank.example.com/", None, UNTOLD),
        ("about:srcdoc", Some(true), OUTER),
        ("about:blank", Some(true), UNTOLD),
        // Cut off, so its host may go on.
        ("https://bank.example.com", Some(true), UNTOLD),
    ] {
        w.all.get_mut(&3).unwrap().address = address.into();
        w.groups = is_page.map(|is| (3, is)).into_iter().collect();
        assert_eq!(places(&w), [OUTER, inner], "{address} {is_page:?}");
    }
    w.all.get_mut(&3).unwrap().address = String::new();
    w.all.get_mut(&3).unwrap().unread.address = true;
    w.groups.clear();
    assert_eq!(places(&w), [OUTER, UNTOLD], "its address couldn't be told");
    w.has(3, "AXTextArea", "", "", &[4, 5]).address = "https://bank.example.com/".into();
    w.groups.insert(3, true);
    assert_eq!(places(&w), [OUTER, "on bank.example.com, in shop.example.com"], "one that is written in");
}

#[test]
fn a_group_of_the_browser_itself_is_no_page() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Shop", "", &[1]);
    w.has(1, "AXGroup", "", "", &[2]).address = "https://shop.example.com/".into();
    w.has(2, "AXButton", "Back", "", &[]);
    w.groups.insert(1, true);
    assert!(w.read(&mut Kept::new(), Scope::Whole).iter().all(|c| !c.place.is_page()));
}

#[test]
fn what_begins_elsewhere_than_its_page_is_on_a_website_that_cant_be_told() {
    let mut w = framed(true);
    marks(&mut w, &[(1, 1), (2, 1), (3, 1), (4, 1), (5, 1)]);
    assert_eq!(places(&w), [OUTER, OUTER]);
    marks(&mut w, &[(3, 2), (4, 2), (5, 2)]);
    assert_eq!(places(&w), [OUTER, UNTOLD]);
    // Its parts stand among those of the page.
    marks(&mut w, &[(3, 1)]);
    assert_eq!(places(&w), [OUTER, UNTOLD]);
    // One that doesn't say.
    marks(&mut w, &[(4, 1), (5, 1)]);
    w.all.get_mut(&4).unwrap().begins.clear();
    let all = w.read(&mut Kept::new(), Scope::Whole);
    assert_eq!([told(&all, "Inner"), told(&all, "Leads")], [UNTOLD, OUTER]);
}

/// A paper in a page of Safari, whose parts say nothing at all, one in the other.
#[test]
fn what_is_in_a_page_that_cant_be_told_is_in_that_same_page() {
    let mut w = framed(true);
    marks(&mut w, &[(1, 1), (2, 1), (5, 1)]);
    w.has(3, "AXGroup", "", "", &[6]);
    w.has(6, "AXGroup", "", "", &[4]);
    w.has(1, "AXWebArea", "", "", &[2, 3, 5]).address = "https://shop.example.com/".into();
    marks(&mut w, &[(1, 1)]);
    let all = w.read(&mut Kept::new(), Scope::Whole);
    let place = |name: &str| all.iter().find(|c| c.label == name).unwrap().place.clone();
    assert_eq!(place("Inner"), Place::page("", Some(&place("Outer"))), "once, and not one for each part");
    assert_eq!(told(&all, "Inner"), UNTOLD);
}

#[test]
fn a_frame_that_says_whose_it_is_keeps_its_name() {
    let mut w = framed(true);
    w.has(3, "AXScrollArea", "", "", &[6]);
    w.has(6, "AXWebArea", "", "", &[4, 5]).address = "https://bank.example.com/".into();
    marks(&mut w, &[(1, 1), (2, 1), (3, 2), (6, 2), (4, 2), (5, 2)]);
    assert_eq!(places(&w), [OUTER, "on bank.example.com, in shop.example.com"]);
}

#[test]
fn a_page_that_changed_while_it_was_read_is_asked_again() {
    let mut w = framed(true);
    marks(&mut w, &[(1, 1), (2, 1), (3, 3), (4, 3), (5, 3)]);
    // The last is asked first: the button's, the page's, both once more.
    *w.moved.borrow_mut() = vec![vec![3], vec![3], vec![2], vec![3]];
    let all = w.read(&mut Kept::new(), Scope::Whole);
    assert_eq!([told(&all, "Outer"), told(&all, "Inner")], [OUTER, OUTER]);
    assert!(w.moved.borrow().is_empty(), "and what comes after it needn't be");
}

#[test]
fn a_row_isnt_called_by_what_a_frame_in_it_says() {
    let mut w = Fake::default();
    w.has(0, "AXWindow", "Shop", "", &[1]);
    w.has(1, "AXWebArea", "", "", &[2]).address = "https://shop.example.com/".into();
    w.has(2, "AXRow", "", "", &[3, 4]);
    w.has(3, "AXStaticText", "", "Order 7", &[]);
    w.has(4, "AXWebArea", "", "", &[5]).address = "https://bank.example.com/".into();
    w.has(5, "AXStaticText", "", "Balance", &[]);
    let all = w.read(&mut Kept::new(), Scope::Whole);
    let row = all.iter().find(|c| c.label.contains("Order")).unwrap();
    assert_eq!(row.label, "Order 7");
    let inner = all.iter().find(|c| c.value == "Balance").unwrap();
    assert_eq!(inner.place.told().unwrap(), "on bank.example.com, in shop.example.com");
    assert!(!all.iter().any(|c| c.value == "Order 7"), "its own words are said once");
}
