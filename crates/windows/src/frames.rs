//! Where in a browser's page another one begins. A website can have the browser keep quiet about it, by a role on the frame: the page in it
//! is then a group, and the kind alone would put a forbidden website into the allowed page around it.

use engine::place::Place;
use engine::view::Role;
use windows::Win32::UI::Accessibility::{UIA_DocumentControlTypeId, UIA_ValueValuePropertyId};

use crate::read::{self, Around, Node};
use crate::uia::{self, Element};
use crate::{drawn, sight};

/// The browser's own number for a frame.
pub(crate) type Frame = (i32, i32);

/// What an element's number says of the frame it is in. Chromium puts that into each, where no website can change it:
/// [`GetRuntimeIdArray`](https://chromium.googlesource.com/chromium/src/+/main/ui/accessibility/platform/ax_platform_node_win.cc).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Own {
    In(Frame),
    /// Made by the browser and not by the page, so it is where what is around it is.
    Bare,
    /// No number as Chromium gives them.
    Odd,
}

fn own(number: &[i32]) -> Own {
    match *number {
        [_, _, _, 0, 0, _] => Own::Bare,
        [_, _, _, a, b, _] => Own::In((a, b)),
        _ => Own::Odd,
    }
}

/// What begins with an element in a page.
#[derive(Debug, PartialEq)]
enum Begins {
    Nothing,
    Page,
    /// A page whose website can't be told. It is never that of the page around it.
    Untold,
}

/// `around` is the frame around it, where Chromium made the page. `root` is whether the browser says that a frame's page begins here.
fn begins(around: Option<Frame>, own: Own, document: bool, root: impl FnOnce() -> bool) -> Begins {
    match (around, own) {
        (Some(_), Own::Odd) => Begins::Untold,
        (Some(around), Own::In(own)) if around != own => {
            if root() {
                Begins::Page
            } else {
                Begins::Untold
            }
        }
        _ if document => Begins::Page,
        _ => Begins::Nothing,
    }
}

/// Whether this is the browser's own beginning of a frame's page. A website can give its elements the same name and an address too, but what is
/// around those is in the same frame.
fn root(e: &Element) -> bool {
    // SAFETY: ordinary calls.
    let (id, around) = unsafe {
        let up = || uia::uia()?.api.RawViewWalker();
        (e.ask(|e| e.CurrentAutomationId()), e.ask(|e| up()?.GetParentElement(e)))
    };
    let apart = |p| own(&Element::from(p).number_in_system()) != own(&e.number_in_system());
    id.is_ok_and(|id| id == "RootWebArea") && around.is_ok_and(apart)
}

/// Puts an element with which another page begins into that one, and gives the frame that what is inside it is in.
pub(crate) fn enters(e: &Element, node: &mut Node, around: &Around) -> Option<Frame> {
    let (document, own) = (read::sort(e) == UIA_DocumentControlTypeId, own(&node.key.0));
    let inside = if let Own::In(own) = own { Some(own) } else { around.frame };
    // Its value is its address, and never the text in it: that is the website's own.
    let page = |node: &mut Node| {
        (node.control.role, node.control.value) = (Role::Page, e.text(UIA_ValueValuePropertyId));
    };
    if around.place.is_page() {
        match begins(around.frame, own, document, || root(e)) {
            Begins::Nothing => return inside.filter(|_| around.frame.is_some()),
            Begins::Page => page(node),
            Begins::Untold => {
                node.control.place = Place::page("", Some(&around.place));
                if node.control.role == Role::Page || document {
                    (node.control.role, node.control.value) = (Role::Page, String::new());
                }
            }
        }
        sight::framed(around.host);
        return inside.filter(|_| around.frame.is_some());
    }
    let role = node.control.role;
    if !document || role != Role::Page && role != Role::Area {
        return None;
    }
    let chromium = drawn::chromium(e);
    // One that can be written in as a whole is a page all the same.
    if role == Role::Area && (chromium || drawn::fox(around.host)) {
        page(node);
    }
    if !chromium || node.control.role != Role::Page {
        return None;
    }
    if !matches!(own, Own::In(_)) {
        // What is in it couldn't be told from a frame in it either.
        node.control.value.clear();
    }
    Some(inside.unwrap_or_default())
}

/// The page and the frame around a control that was read.
pub(crate) fn around(node: &Node) -> (Place, Option<Frame>) {
    let own = if let Own::In(own) = own(&node.key.0) { Some(own) } else { None };
    match &node.control.place {
        // A page is on itself. What it is in is around it, and has another frame.
        Place::Page(page) if node.control.role == Role::Page => {
            (page.within.clone().map_or(Place::App, Place::Page), own.map(|_| (0, 0)))
        }
        place => (place.clone(), own),
    }
}

#[cfg(test)]
#[path = "../tests/unit/frames.rs"]
mod tests;
