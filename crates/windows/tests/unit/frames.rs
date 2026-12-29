use engine::view::Id;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use super::*;
use crate::session::Session;
use crate::{No, classic};

const PAGE: Option<Frame> = Some((6, 20));

#[test]
fn the_browsers_number_says_which_frame_it_is_in() {
    // As Chrome gave them: a page, a frame in it, and a part of the browser's own window.
    assert_eq!(own(&[42, 262284, 4, 6, 20, 17]), Own::In((6, 20)));
    assert_eq!(own(&[42, 262284, 4, 7, 21, 22]), Own::In((7, 21)));
    assert_eq!(own(&[42, 262284, 4, 0, 0, 712]), Own::Bare);
    assert_eq!(own(&[42, 262284]), Own::Odd);
    assert_eq!(own(&[42, 262284, 4, 6, 20, 1, 17]), Own::Odd);
    assert_eq!(own(&[]), Own::Odd);
}

#[test]
fn another_page_begins_where_the_number_changes_whatever_the_website_says() {
    let other = Own::In((7, 21));
    assert_eq!(begins(PAGE, other, false, || true), Begins::Page);
    assert_eq!(begins(PAGE, other, true, || true), Begins::Page);
    // Its address counts only by the browser's word, and without it the page is never the one around it.
    assert_eq!(begins(PAGE, other, false, || false), Begins::Untold);
    assert_eq!(begins(PAGE, other, true, || false), Begins::Untold);
    assert_eq!(begins(PAGE, Own::In((6, 20)), false, || true), Begins::Nothing);
}

/// `role="document"` on a part of a page, as dialogs have it, and what Chromium puts around a frame look alike but for what is in them.
#[test]
fn a_part_that_the_page_calls_a_document_is_no_page_of_its_own() {
    let (here, other) = (Own::In((6, 20)), Own::In((7, 21)));
    assert!(part(PAGE, here, || vec![here, other]));
    assert!(!part(PAGE, here, || vec![other]), "around another frame");
    assert!(!part(PAGE, here, Vec::new), "that frame's page is still to come");
    assert!(!part(PAGE, other, || vec![other, here]), "another frame's own page");
    assert!(!part(PAGE, Own::Bare, || vec![here]) && !part(PAGE, Own::Odd, || vec![here]));
    assert!(!part(None, here, || vec![here]) && !part(None, Own::Odd, || vec![Own::Odd]), "not Chromium's");
}

#[test]
fn a_number_that_says_nothing_is_not_taken_for_the_same_page() {
    assert_eq!(begins(PAGE, Own::Odd, false, || true), Begins::Untold);
    assert_eq!(begins(PAGE, Own::Bare, false, || true), Begins::Nothing);
    // Where Chromium didn't make the page, its kind alone tells, as ever.
    assert_eq!(begins(None, Own::Odd, false, || true), Begins::Nothing);
    assert_eq!(begins(None, Own::Odd, true, || false), Begins::Page);
}

#[test]
fn what_can_not_be_asked_says_nothing_of_whose_page_it_is() {
    let gone = Element(None);
    // Something of a page in the browser's window without one around it: whose it is isn't known, and it isn't the browser's own.
    let control = Control { role: Role::Area, value: "theirs".into(), ..Control::default() };
    let mut node = Node { key: (vec![42, 262284, 4, 6, 20, 17], 0), ..read::bare(&gone, control, 0) };
    assert_eq!(enters(&gone, &mut node, &Around::default()), PAGE);
    assert_eq!((node.control.role, &*node.control.value), (Role::Page, ""));
    assert!(!root(&gone));
}

/// A forbidden website can write all but the number: a text field with that name, and an allowed address in it.
#[test]
fn only_the_browser_can_begin_a_page_in_another_frame() {
    let (outer, inner) = (Own::In((6, 20)), Own::In((7, 21)));
    let forged = |around, inside| leads("RootWebArea", Some(true), around, inside);
    assert!(forged(outer, inner) && forged(Own::Bare, inner), "the browser's own");
    assert!(!forged(inner, inner), "what is around it is in the same frame");
    assert!(!forged(Own::Odd, inner) && !forged(outer, Own::Odd) && !forged(outer, Own::Bare));
    assert!(!leads("Pay", Some(true), outer, inner));
    assert!(!leads("RootWebArea", Some(false), outer, inner) && !leads("RootWebArea", None, outer, inner));
}

#[test]
fn a_yes_for_one_website_is_none_for_another_that_was_read_since() {
    let on = |pages: &[&str]| {
        let place = pages.iter().rev().fold(Place::App, |around, page| Place::page(page, Some(&around)));
        Control { role: Role::Button, label: "Pay".into(), place, ..Control::default() }
    };
    let (allowed, forbidden, outer) = ("https://a.example/", "https://b.example/", "https://c.example/");
    let judged = on(&[allowed, outer]);
    assert!(!another(&judged, &on(&[allowed, outer])));
    // The frame went on, and another look has read it: the last read and the control agree, and the yes was for neither.
    assert!(another(&judged, &on(&[forbidden, outer])));
    assert!(another(&judged, &on(&["", outer])), "whose it is can't be told now");
    assert!(another(&judged, &on(&[])), "it is in no page any more");
    assert!(another(&on(&[]), &judged));
    // The engine leaves out empty pages around.
    assert!(!another(&on(&[allowed]), &on(&[allowed, "", outer])));
    assert!(
        another(&judged, &on(&["devtools://devtools/bundled/inspector.html"])),
        "it has gone to the browser's tools"
    );
    assert!(another(&judged, &Control { label: "Delete".into(), ..judged.clone() }));
}

/// The same through a whole step's own check. A control that needs no browser: the option of a pop-up that is never shown.
#[test]
fn a_step_asks_whose_page_it_is_now() {
    let style = WINDOW_STYLE((CBS_DROPDOWNLIST | CBS_HASSTRINGS) as u32);
    // SAFETY: a window of our own, which is never shown and gone at the end, and a text that lives for the call.
    let (popup, desktop) = unsafe {
        let popup = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("COMBOBOX"),
            None,
            style,
            0,
            0,
            50,
            50,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
        .unwrap();
        SendMessageW(popup, CB_ADDSTRING, Some(WPARAM(0)), Some(LPARAM(w!("Pay").as_ptr() as isize)));
        (popup, uia::uia().unwrap().api.GetRootElement().unwrap())
    };
    let on = |page: &str| {
        let control = Control { place: Place::page(page, None), ..Control::default() };
        let of = Node { window: popup.0 as isize, ..read::bare(&desktop.clone().into(), control, 0) };
        let mut option = classic::options(&of).remove(0);
        option.control.id = Id(1);
        option
    };
    let (allowed, forbidden) = (on("https://a.example/"), on("https://b.example/"));
    let mut session = Session::new(std::process::id());
    session.nodes.insert(Id(1), allowed.clone());
    assert!(session.same(&allowed.control).is_ok());
    // Another look has read it since.
    session.nodes.insert(Id(1), forbidden);
    assert!(matches!(session.same(&allowed.control), Err(No::Changed)));
    // SAFETY: made above, by this thread.
    unsafe { DestroyWindow(popup) }.unwrap();
}
