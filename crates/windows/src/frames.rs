//! Where in a browser's page another one begins. A website can have the browser keep quiet about it, by a role on the frame: the page in it
//! is then a group, and the kind alone would put a forbidden website into the allowed page around it.

use engine::place::Place;
use engine::view::Role;
use windows::Win32::UI::Accessibility::{UIA_DocumentControlTypeId, UIA_ValueValuePropertyId};

use crate::read::{self, Around, Node};
use crate::uia::Element;
use crate::{drawn, sight};

/// The browser's own number for a frame.
pub(crate) type Frame = (i32, i32);

/// The frame that a control is in. Chromium puts it into the number of each, where no website can change it:
/// [`GetRuntimeIdArray`](https://chromium.googlesource.com/chromium/src/+/main/ui/accessibility/platform/ax_platform_node_win.cc).
pub(crate) fn of(number: &[i32]) -> Option<Frame> {
    let [.., a, b, _] = *number else { return None };
    (number.len() == 6 && (a, b) != (0, 0)).then_some((a, b))
}

/// The page and the frame around a control that was read.
pub(crate) fn around(node: &Node) -> (Place, Option<Frame>) {
    match &node.control.place {
        // A page is on itself. What it is in is around it, and has another frame.
        Place::Page(page) if node.control.role == Role::Page => {
            (page.within.clone().map_or(Place::App, Place::Page), Some((0, 0)))
        }
        place => (place.clone(), of(&node.key.0)),
    }
}

/// Whether another page begins with this, by the frames of what is around it and of itself. Where one has none, by what else the browser says.
fn other(around: Option<Frame>, own: Option<Frame>, says: impl FnOnce() -> bool) -> bool {
    match (around, own) {
        (Some(around), Some(own)) => around != own,
        _ => says(),
    }
}

/// Sees whether another page begins here, and puts it there. What it begins with is a page, whatever the browser calls it, if that has its address.
pub(crate) fn begins(e: &Element, node: &mut Node, around: &Around) {
    let document = read::sort(e) == UIA_DocumentControlTypeId;
    // SAFETY: an ordinary call.
    let root = || e.ask(|e| unsafe { e.CurrentAutomationId() }).is_ok_and(|id| id == "RootWebArea");
    if !around.place.is_page() {
        // One that can be written in as a whole is a page all the same.
        if document && node.control.role == Role::Area && drawn::browsers(e, around.host) {
            is_page(e, node);
        }
        return;
    }
    if document || other(around.frame, of(&node.key.0), root) {
        sight::framed(around.host);
        if document || root() {
            is_page(e, node);
        } else {
            // Its address isn't told here. It is never that of the page around it.
            node.control.place = Place::page("", Some(&around.place));
        }
    }
}

/// Its value is its address, and never the text in it: that is the website's own.
fn is_page(e: &Element, node: &mut Node) {
    (node.control.role, node.control.value) = (Role::Page, e.text(UIA_ValueValuePropertyId));
}

#[cfg(test)]
#[path = "../tests/unit/frames.rs"]
mod tests;
