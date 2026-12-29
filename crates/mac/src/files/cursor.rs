//! Where a key, a text or the cursor goes while a window for files is there. A file's name takes text, which renames the file, and
//! what has the cursor while a name is written needn't say that it is one. So it goes by what that is in, up to its window.

use std::sync::LazyLock;

use engine::chord::Stays;
use engine::hands::Moment;

use crate::act::No;
use crate::ax::{El, Names, Value};
use crate::session::Session;

const NAME: &str = "it is the name of a file, which could be renamed. Click it, or the row that it is in";
const UNKNOWN: &str = "a window for files is open, and it can't be told that this isn't the name of a file, which could be \
    renamed. Click its buttons and rows instead";
/// Whoever presses it may not know of such a window, unless the cursor is in there.
pub(crate) const NOT_NOW: &str =
    "it can't be used now, so nothing was sent. Look again, and use what shows there";
const OPENS: &str = "it could give the website a file that the person wasn't asked about. Click the button that opens \
    instead, or use `choose`";
/// The field that "Rename" in such a window brings up. It is in a small window of its own, which hangs on nothing and says nothing
/// of a file (Safari and Chrome on 15, run 52432080961).
const RENAMES: &str = "ShrinkToFit Text Field";
/// What shows files.
const LISTS: [&str; 4] = ["AXOutline", "AXTable", "AXList", "AXBrowser"];
/// Windows in windows for files are less deep than this.
const DEEP: usize = 40;

/// What is to go there.
#[derive(Clone, Copy)]
pub(crate) enum Sent {
    /// The cursor, or a text.
    Text,
    /// A key that opens nothing by itself.
    Key(Stays),
    /// All else: other keys, a menu item, a double click.
    Other,
}

/// One thing around the cursor, from the inside out.
#[derive(Default)]
pub(super) struct Around {
    pub(super) role: String,
    pub(super) subrole: String,
    pub(super) id: String,
    /// Whether it says which file it is.
    pub(super) file: bool,
    /// Whether a window for files hangs on it.
    pub(super) under: bool,
}

/// Why this doesn't go to what has all that around it, itself first, while a window that opens files is `open`.
pub(super) fn refused(all: &[Around], open: bool, sent: Sent) -> Option<&'static str> {
    let panel = |a: &Around| matches!(a.id.as_str(), "open-panel" | "save-panel");
    let first = all.first();
    if first.is_some_and(|a| a.id == RENAMES) {
        return Some(NAME);
    }
    let Some(at) = all.iter().position(panel) else {
        // The page behind such a window is off, and a window alone says nothing.
        let nothing =
            first.is_none_or(|a| matches!(a.role.as_str(), "AXApplication" | "AXWindow" | "AXSheet"));
        // Nor is a small window beside it known to be another of the app's own.
        let odd = |a: &Around| a.under || a.role == "AXWindow" && a.subrole != "AXStandardWindow";
        return (open && (nothing || all.iter().any(odd))).then_some(NOT_NOW);
    };
    if all[..at].iter().any(|a| a.file || matches!(a.role.as_str(), "AXRow" | "AXCell")) {
        return Some(NAME);
    }
    if all[at].id != "open-panel" {
        return None;
    }
    let Some(first) = first.filter(|_| at > 0) else { return Some(UNKNOWN) };
    let (lists, searches) = (LISTS.contains(&&*first.role), first.subrole == "AXSearchField");
    match sent {
        Sent::Other => Some(OPENS),
        Sent::Key(Stays::Types) if !lists && !searches => Some(OPENS),
        Sent::Key(Stays::Takes) if !searches => Some(OPENS),
        _ => {
            let writes = first.role.starts_with("AXText") || first.role == "AXComboBox";
            (writes && !searches).then_some(UNKNOWN)
        }
    }
}

/// What goes to a page goes to no window for files, but for a key where one hangs on the window with that page.
pub(crate) fn may_go_to_page(s: &Session, el: &El, until: Moment) -> Result<(), No> {
    let window = || el.get("AXWindow", until).ok()?.element();
    let free = !s.files.are_open(until) || window().is_some_and(|w| !s.files.hangs_on(&w, until));
    if free { Ok(()) } else { Err(No::Cannot(NOT_NOW)) }
}

/// Not to a file's name, and with a window that opens files there only to what is known to be none.
pub(crate) fn may_go(s: &Session, el: Option<&El>, sent: Sent, until: Moment) -> Result<(), No> {
    static ASKED: LazyLock<Names> =
        LazyLock::new(|| Names::new(&["AXRole", "AXSubrole", "AXIdentifier", "AXFilename", "AXParent"]));
    let open = s.files.are_open(until);
    // Where files are saved such a field has the app's attention, and not the dialog. In Finder it is anybody's to use.
    let renames = || s.key != "com.apple.finder" && el.is_some_and(|el| super::is(el, RENAMES, until));
    if !open && !s.in_dialog(until)? && !renames() {
        return Ok(());
    }
    let (mut all, mut at) = (Vec::new(), el.cloned());
    while let Some(el) = at {
        let told = el.ask(&ASKED, until)?;
        let [role, subrole, id, file, parent] = &told[..] else { return Err(No::Hung) };
        if all.len() == DEEP || file.unclear() || open && told.iter().any(Value::unclear) {
            return Err(No::Cannot(NOT_NOW));
        }
        let under = s.files.hangs_on(&el, until);
        let [role, subrole, id, file] = [role, subrole, id, file].map(Value::text);
        all.push(Around { role, subrole, id, file: !file.is_empty(), under });
        at = parent.element();
    }
    refused(&all, open, sent).map_or(Ok(()), |why| Err(No::Cannot(why)))
}
