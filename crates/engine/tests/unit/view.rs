use super::*;

/// One with the cursor in it isn't empty, and in a window that wasn't read whole nobody knows.
#[test]
fn a_page_is_only_left_out_if_nothing_can_be_in_it() {
    let page = |id, address| Control {
        id: Id(id),
        role: Role::Page,
        depth: 1,
        place: Place::page(address, None),
        ..Control::default()
    };
    let view = View { controls: vec![page(1, "https://example.com/"), page(2, "")], ..View::default() };
    assert_eq!(view.clone().settled().controls.len(), 1);
    assert_eq!(View { focus: Some(Id(2)), ..view.clone() }.settled().controls.len(), 2);
    assert_eq!(View { cut: true, ..view }.settled().controls.len(), 2);
}

/// A window with a dialog in it, and beside that a group with a button: `(role, depth, label)`.
fn beside() -> View {
    let all = [
        (Role::Window, 0, "Shop"),
        (Role::Dialog, 1, "Cookies"),
        (Role::Button, 2, "Reject"),
        (Role::Group, 1, "Cart"),
        (Role::Text, 2, "All items will be deleted"),
        (Role::Button, 2, "Go on"),
    ];
    let all = all.into_iter().zip(0..);
    let controls = all.map(|((role, depth, label), id)| Control {
        id: Id(id),
        role,
        depth,
        label: label.to_owned(),
        ..Control::default()
    });
    View { controls: controls.collect(), ..View::default() }
}

#[test]
fn what_stands_beside_a_dialog_is_not_in_it() {
    let view = beside();
    let labels = |all: &[Control]| all.iter().map(|c| c.label.clone()).collect::<Vec<_>>();
    assert_eq!(labels(view.around(Id(2))), ["Cookies", "Reject"]);
    assert_eq!(labels(view.dialog(Id(2)).unwrap()), ["Cookies", "Reject"]);
    for id in [Id(4), Id(5)] {
        assert_eq!(view.around(id).len(), 6, "{:?}", labels(view.around(id)));
        assert!(view.dialog(id).is_none());
    }
    // The dialog itself is in the window.
    assert_eq!((view.around(Id(1)).len(), view.dialog(Id(1)).is_none()), (6, true));
}

/// A browser can show a document in a frame as a page in a page in a page (run 52621220510). None can be told, and the outer two
/// mostly say nothing. The document's words stay.
#[test]
fn only_the_empty_pages_around_a_page_are_left_out() {
    let around = Place::page("https://a.example/", None);
    let viewer = Place::page("", Some(&around));
    let plugin = Place::page("", Some(&viewer));
    let document = Place::page("", Some(&plugin));
    let one = |id, depth, role, label: &str, place: &Place| Control {
        id: Id(id),
        depth,
        role,
        label: label.into(),
        place: place.clone(),
        ..Control::default()
    };
    let controls = vec![
        one(1, 0, Role::Window, "", &Place::App),
        one(2, 1, Role::Page, "Outer", &around),
        one(3, 2, Role::Page, "a.pdf", &viewer),
        one(4, 3, Role::Page, "", &plugin),
        one(5, 4, Role::Page, "", &document),
        one(6, 5, Role::Text, "Invoice words", &document),
    ];
    let left = View { controls, ..View::default() }.settled().controls;
    assert_eq!(left.iter().map(|c| c.id.0).collect::<Vec<_>>(), [1, 2, 5, 6]);
    assert!(left[3].place.sites().contains(&&Site::Untold) && left[3].place.pages().len() == 2);
}
