//! Where in a browser's page another one begins. A website can have the browser keep quiet about it, by a role on the frame: the page in it
//! is then a group, and the kind alone would put a forbidden website into the allowed page around it.

use engine::place::Place;
use engine::view::{Control, Role};
use windows::Win32::UI::Accessibility::{
    IUIAutomationTextPattern, UIA_DocumentControlTypeId, UIA_TextPatternId, UIA_ValueValuePropertyId,
};

use crate::drawn;
use crate::read::{self, Around, Node};
use crate::uia::{self, Element};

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

/// What is around it, also what a look leaves out.
fn up(e: &Element) -> Option<Element> {
    // SAFETY: ordinary calls.
    e.ask(|e| unsafe { uia::uia()?.api.RawViewWalker()?.GetParentElement(e) }).ok().map(Element::from)
}

/// Whether it has a text of its own, as a page does. Nothing if it can't be asked.
fn has_text(e: &Element) -> Option<bool> {
    // SAFETY: an ordinary call; the type is checked by the interface's own query.
    match e.ask(|e| unsafe { e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) }) {
        Err(e) if e.code().is_ok() => Some(false),
        said => said.ok().map(|_| true),
    }
}

fn root(e: &Element) -> bool {
    // SAFETY: an ordinary call.
    let id = e.ask(|e| unsafe { e.CurrentAutomationId() }).unwrap_or_default();
    let around = up(e).map_or(Own::Odd, |up| own(&up.number_in_system()));
    leads(&id.to_string(), has_text(e), around, own(&e.number_in_system()))
}

/// Whether this is the browser's own beginning of a frame's page, and never if something couldn't be asked. A website can give its elements
/// the same name, an address and a text pattern too. But what is around those is in the same frame.
fn leads(id: &str, text: Option<bool>, around: Own, inside: Own) -> bool {
    let another = around != inside && around != Own::Odd && matches!(inside, Own::In(_));
    id == "RootWebArea" && text == Some(true) && another
}

/// Whether a document is a part of the page around it, by a role that the page gave it. It has things in it that are in the same frame. What
/// Chromium puts around another frame has none, and also one that holds such a frame says nothing of it: that begins by its own number.
fn part(around: Option<Frame>, its: Own, kids: impl FnOnce() -> Vec<Own>) -> bool {
    let same = |o: &Own| matches!(o, Own::In(own) if Some(*own) == around);
    same(&its) && kids().iter().any(same)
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
        let kids = || e.kids().iter().map(|k| self::own(&k.number_in_system())).collect();
        let document = document && !part(around.frame, own, kids);
        if !document && node.control.role == Role::Page {
            node.control.role = Role::Group;
        }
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
        return inside.filter(|_| around.frame.is_some());
    }
    // The topmost page. A role on it changes nothing: the browser calls it a document whatever the website says. Should something of a page
    // ever stand in the browser's window without one, it is of a website that can't be told, and not the browser's own.
    let (role, numbered) = (node.control.role, matches!(own, Own::In(_)));
    if !(numbered || document && matches!(role, Role::Page | Role::Area)) || !drawn::chromium(e) {
        if document && role == Role::Area && drawn::fox(around.host) {
            page(node);
        }
        return None;
    }
    // One that can be written in as a whole is a page all the same.
    page(node);
    if !(document && numbered) {
        node.control.value.clear();
    }
    Some(inside.unwrap_or_default())
}

/// Whether this isn't the control any more that was judged. Its page can have gone to another website and been read again since, by another
/// agent's look, and then it only agrees with that look.
pub(crate) fn another(judged: &Control, now: &Control) -> bool {
    let (was, is) = (judged.place.sites(), now.place.sites());
    is.first() != was.first()
        || now.role != judged.role
        || now.label != judged.label
        || now.secure != judged.secure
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
