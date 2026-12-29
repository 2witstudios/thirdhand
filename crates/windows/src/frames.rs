//! Where in a browser's page another one begins. A website can have the browser keep quiet about it, by a role on the frame: the page in it
//! is then a group, and the kind alone would put a forbidden website into the allowed page around it.

use engine::place::{Place, Site};
use engine::view::{Control, Role};
use windows::Win32::UI::Accessibility::{
    IUIAutomationTextPattern, IUIAutomationValuePattern, UIA_DocumentControlTypeId, UIA_PATTERN_ID,
    UIA_TextPatternId, UIA_ValuePatternId, UIA_ValueValuePropertyId,
};
use windows::core::Interface;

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

/// What it can do, or that it can't. Nothing if it can't be asked.
fn offers<T: Interface>(e: &Element, pattern: UIA_PATTERN_ID) -> Option<Option<T>> {
    // SAFETY: an ordinary call; the type is checked by the interface's own query.
    match e.ask(|e| unsafe { e.GetCurrentPatternAs::<T>(pattern) }) {
        Err(e) if e.code().is_ok() => Some(None),
        said => said.ok().map(Some),
    }
}

/// Whether this is the browser's own beginning of a frame's page. Nothing if it can't be asked. A website can give its elements the same name
/// and an address too. But what is around those is in the same frame, and a link or a group has no text pattern.
fn root(e: &Element) -> Option<bool> {
    // SAFETY: an ordinary call.
    if e.ask(|e| unsafe { e.CurrentAutomationId() }).ok()? != "RootWebArea"
        || offers::<IUIAutomationTextPattern>(e, UIA_TextPatternId)?.is_none()
    {
        return Some(false);
    }
    leads(own(&up(e)?.number_in_system()), own(&e.number_in_system()))
}

/// Whether the one is in another frame than the other, which is in it. Nothing if a number doesn't say.
fn leads(around: Own, inside: Own) -> Option<bool> {
    let known = around != Own::Odd && inside != Own::Odd;
    known.then_some(around != inside && inside != Own::Bare)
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
        match begins(around.frame, own, document, || root(e) == Some(true)) {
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

/// The nearest around it with which a page begins. Nothing if there is none, or if one on the way can't be asked: the page would be taken for
/// the one around it.
fn nearest<T>(from: T, up: impl Fn(&T) -> Option<T>, begins: impl Fn(&T) -> Option<bool>) -> Option<T> {
    let around = std::iter::successors(up(&from), &up).take(200);
    around.map(|e| begins(&e).map(|page| (e, page))).find(|e| e.as_ref().is_none_or(|e| e.1))?.map(|e| e.0)
}

/// Whether a control is still in the page it was found in: the browser is asked for that page's address again. Its number alone doesn't say so, as
/// Chromium counts what is in a page anew for each website. If it can't be asked, it isn't known to be there.
pub(crate) fn stays(node: &Node) -> bool {
    let began = std::time::Instant::now();
    let stays = stays_(node);
    if node.control.in_page() && node.control.role != Role::Page {
        crate::clock::trace(&format!("ASKED AGAIN {stays} {} us", began.elapsed().as_micros()));
    }
    stays
}

fn stays_(node: &Node) -> bool {
    let Place::Page(page) = &node.control.place else { return true };
    if node.control.role == Role::Page {
        return true;
    }
    let begins = |e: &Element| {
        // SAFETY: an ordinary call.
        let sort = e.ask(|e| unsafe { e.CurrentControlType() }).ok()?;
        if sort == UIA_DocumentControlTypeId { Some(true) } else { root(e) }
    };
    let address = |e: Element| match offers::<IUIAutomationValuePattern>(&e, UIA_ValuePatternId)? {
        // SAFETY: an ordinary call.
        Some(v) => unsafe { v.CurrentValue() }.ok().map(|v| v.to_string()),
        None => Some(String::new()),
    };
    let within = page.within.clone().map(Place::Page);
    let now = nearest(node.element.clone(), up, begins).and_then(address);
    now.is_some_and(|now| Place::page(&now, within.as_ref()) == node.control.place)
}

/// Whether this isn't the control any more that was judged. Its page can have gone to another website and been read again since, by another
/// agent's look, and then it only agrees with that look. The engine changes nothing of the page itself, but shows a page in its developer tools.
pub(crate) fn another(judged: &Control, now: &Control) -> bool {
    let (was, is) = (judged.place.sites(), now.place.sites());
    let moved = is.first() != was.first() && is.first() != Some(&&Site::Tools);
    moved || now.role != judged.role || now.label != judged.label || now.secure != judged.secure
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
