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
