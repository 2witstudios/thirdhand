//! Pages in Firefox aren't told or used. One that a browser doesn't draw it goes on telling as it last was, without a word: a button in it
//! can have become another meanwhile. Firefox doesn't say when that is so. For Chrome and Edge it isn't looked at yet: a known limit.

use engine::hands::Action;
use engine::view::{Control, Role};
use windows::Win32::UI::WindowsAndMessaging::IsIconic;

use crate::desk::{self, at};
use crate::read::{self, Key, Node, Walk};
use crate::session::Session;
use crate::uia::Element;
use crate::{No, pages};

/// Nothing Firefox says of its pages that we know of tells when they are drawn. Goes once something does.
const FIREFOX: &str = "Firefox, and browsers built on it, don't say whether they are drawing it, so waiting or a new tab doesn't help. Chrome and Edge can be used";
/// Said to whoever kept a control from elsewhere: a look tells none of these.
const FOX: No = No::Cannot(
    "pages in Firefox, and in browsers built on it, aren't used. Nothing was done. Chrome and Edge can be used",
);

/// Whether this window is Firefox's, or one of a browser built on it.
fn fox(top: isize) -> bool {
    desk::class(top).starts_with("Mozilla")
}

/// What a look finds of the pages in the windows it reads.
#[derive(Default)]
pub(crate) struct Drawing {
    /// The window that is being read, and how many controls there were before it.
    top: isize,
    first: usize,
    /// The windows of Firefox in which a page was found.
    refused: Vec<isize>,
    /// The windows with a page that isn't told: what stands for each, and why.
    pub(crate) lacking: Vec<(Key, &'static str)>,
}

impl Drawing {
    pub(crate) fn begins(&mut self, top: isize, first: usize) {
        (self.top, self.first) = (top, first);
    }
}

impl Walk {
    /// Whether this page can be read.
    pub(crate) fn draws(&mut self, e: &Element, page: &Key) -> bool {
        self.page.get_or_insert_with(|| page.clone());
        let top = self.drawing.top;
        if fox(top) {
            self.drawing.refused.push(top);
            return false;
        }
        self.busy |= pages::busy(e);
        true
    }

    /// A window was read. If it has a page of Firefox's, that is told, also if the window has no name.
    pub(crate) fn names_undrawn(&mut self, root: &Element) {
        let (top, first) = (self.drawing.top, self.drawing.first);
        // At first it may not tell that there is a page yet. Its menus have another class, and mostly no page.
        if !self.drawing.refused.contains(&top) && desk::class(top) != "MozillaWindowClass" {
            return;
        }
        if self.nodes.len() == first {
            let window = Control { role: Role::Window, ..Control::default() };
            let key = (root.number_in_system(), read::sort(root).0);
            self.nodes.push(Node { key, ..read::bare(root, window, top) });
        }
        self.drawing.lacking.push((self.nodes[first].key.clone(), FIREFOX));
    }
}

/// Right before a step: it doesn't reach a page in Firefox. A list is closed whatever came.
pub(crate) fn before(s: &Session, action: &Action) -> Result<(), No> {
    let node = action.control().map(|c| c.id).or(s.cursor).and_then(|id| s.nodes.get(&id));
    let there = node.is_some_and(|n| n.control.in_page() && fox(desk::root(n.host)));
    if there && !matches!(action, Action::Fold(_)) { Err(FOX) } else { Ok(()) }
}

pub(crate) fn folded(top: isize) -> bool {
    // SAFETY: takes a handle; for none it says no.
    unsafe { IsIconic(at(top)) }.as_bool()
}
