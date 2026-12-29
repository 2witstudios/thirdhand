//! What isn't used from here in Windows' own windows for opening and saving files. A file's name takes a text there, which renames the
//! file, and so do a menu, a key and a folder's name in the tree. So everything is left alone but what is known, by the numbers and
//! names that Windows gives its parts and never by what they are called.

use std::collections::HashMap;

use engine::chord::{Chord, Stays};
use engine::hands::{Action, Moment};
use engine::view::{Id, Role};
use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetWindow, IDCANCEL, IDOK};

use crate::desk::{self, Win, at, class, id_in_parent, parent};
use crate::read::Node;
use crate::session::Session;
use crate::{No, files, uia};

const WHY: &str = "A window of Windows' own for files is open. Only its rows, its search field, the field for the file's name and \
    the buttons that open, save and cancel are used there: anything else could rename a file or throw it away. So nothing was done.";
const NAME: &str = "it is the name of a file or a folder, which this would change";
/// Whoever hears it may not know of such a window.
const NOT_NOW: &str = "it can't be used now, so nothing was done. Look again, and use what shows there";
const KEYS: &str =
    "in a window for files this could do what nobody was asked about. Click its rows and buttons instead";

/// What shows files or folders in a dialog: today's windows, those of older apps, and the one that only chooses a folder.
const VIEWS: [&str; 3] =
    ["DUIViewWndClassName", "SHELLDLL_DefView", "SHBrowseForFolder ShellNameSpace Control"];
/// The field for the name of a file that is to be saved. In a window that opens files it is [`files::NAME`].
const SAVED: usize = 1001;
/// The same fields as UI Automation names them, the second by the box around it, and the one that searches, which has no window of its own.
const FIELDS: [&str; 3] = ["1148", SAVED_IN, SEARCHES];
const SAVED_IN: &str = "FileNameControlHost";
const SEARCHES: &str = "SearchEditBox";
/// A chain of windows is less long than this.
const DEEP: usize = 40;

/// Whether it is such a window.
fn is_one(window: isize) -> bool {
    class(window) == files::DIALOG && desk::inside(window).iter().any(|w| VIEWS.contains(&&*class(*w)))
}

fn open(windows: &[Win]) -> Vec<isize> {
    windows.iter().map(|w| w.handle).filter(|w| is_one(*w)).collect()
}

/// Whether this window is there for one of those.
fn over(window: isize, open: &[isize]) -> bool {
    // SAFETY: takes a handle.
    let owner = |w: &isize| unsafe { GetWindow(at(*w), GW_OWNER) }.ok().map(|o| o.0 as isize);
    std::iter::successors(owner(&window), owner).take(DEEP).any(|w| open.contains(&w))
}

/// Whether this may be used while those are open.
fn known(node: &Node, open: &[isize]) -> bool {
    let (role, top) = (node.control.role, desk::root(node.host));
    if node.control.in_page() || !role.acts() {
        return true;
    }
    if !open.contains(&top) {
        // A menu comes up in a window of its own, and so can the field for a new name.
        return role != Role::MenuItem && !(role.writes() && over(top, open));
    }
    match role {
        Role::Row | Role::Disclosure => true,
        Role::Button => {
            let one = [IDOK, IDCANCEL].iter().any(|b| b.0 as usize == id_in_parent(node.window));
            one && node.window != 0 && parent(node.window) == Some(top)
        }
        // SAFETY: an ordinary call.
        role if role.writes() => (node.element.ask(|e| unsafe { e.CurrentAutomationId() }))
            .is_ok_and(|id| FIELDS.contains(&&*id.to_string())),
        _ => false,
    }
}

/// What isn't used of all these, as a read tells them.
pub(crate) fn withheld(nodes: &HashMap<Id, Node>, windows: &[Win]) -> Vec<(Id, &'static str)> {
    let open = open(windows);
    if open.is_empty() {
        return Vec::new();
    }
    nodes.iter().filter(|(_, n)| !known(n, &open)).map(|(id, _)| (*id, WHY)).collect()
}

/// Whether this step goes, looked at right now. Keys are judged where they are sent.
pub(crate) fn may(s: &Session, action: &Action) -> Result<(), No> {
    let open = open(&s.windows());
    if open.is_empty() || matches!(action, Action::Keys(..) | Action::Front | Action::Start(_)) {
        return Ok(());
    }
    // An item of the menu bar works on whatever has the cursor.
    let Some(node) = action.control().and_then(|c| s.nodes.get(&c.id)) else {
        return Err(No::Cannot(NOT_NOW));
    };
    // A row takes a text too: its file's new name.
    let names = matches!(action, Action::Write(..)) && !node.control.role.writes();
    if names && open.contains(&desk::root(node.host)) {
        return Err(No::Cannot(NAME));
    }
    if known(node, &open) { Ok(()) } else { Err(No::Cannot(NOT_NOW)) }
}

/// What has the cursor in such a window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    /// The field for a file's name, below the files.
    Path,
    Search,
    Button,
    List,
    /// All else, as a name that is being written.
    Unknown,
}

fn place(cursor: isize, until: Moment) -> Place {
    let number = id_in_parent(cursor);
    match &*class(cursor) {
        "Edit" if number == files::NAME => Place::Path,
        // A number that any field could have. No window's class tells the box around this one, only UI Automation does.
        "Edit" if number == SAVED => match told(until, move || uia::window(cursor, true).ok()?.around()) {
            Some((id, _)) if id == SAVED_IN => Place::Path,
            _ => Place::Unknown,
        },
        "Edit" => Place::Unknown,
        "Button" if [IDOK, IDCANCEL].iter().any(|b| b.0 as usize == number) => Place::Button,
        "SysTreeView32" | "SysListView32" => Place::List,
        _ => drawn(until),
    }
}

/// The same of what has no window of its own.
fn drawn(until: Moment) -> Place {
    let place = seen(until);
    if let Some(ms) = std::env::var("TRIAL_PAUSE").ok().and_then(|ms| ms.parse().ok())
        && place == Place::Search
    {
        crate::clock::trace("a pause after the look at the window for files");
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    place
}

fn seen(until: Moment) -> Place {
    match told(until, uia::focused) {
        Some((id, _)) if id == SEARCHES => Place::Search,
        Some((_, class)) if ["UIItem", "UIItemsView"].contains(&&*class) => Place::List,
        _ => Place::Unknown,
    }
}

/// The name and the class that UI Automation has for something.
fn told(
    until: Moment,
    what: impl FnOnce() -> Option<uia::Element> + Send + 'static,
) -> Option<(String, String)> {
    uia::in_time(until, move || {
        let e = what()?;
        // SAFETY: an ordinary call.
        let id = e.ask(|e| unsafe { e.CurrentAutomationId() }).ok()?;
        // SAFETY: the same.
        let class = e.ask(|e| unsafe { e.CurrentClassName() }).ok()?;
        Some((id.to_string(), class.to_string()))
    })
}

/// Whether this key goes there. Most others work on the chosen file, or on the window: Ctrl+Shift+N makes a folder from any of these.
fn goes(place: Place, chord: &Chord) -> bool {
    let plain = !chord.commands() && !chord.alt && !chord.shift;
    match (place, chord.stays()) {
        (Place::Unknown, _) => false,
        (_, Some(Stays::Moves)) => true,
        // Return presses the window's button, which is asked about.
        (Place::Path | Place::Search, stays) => stays.is_some() || plain && chord.is("return"),
        (Place::Button, _) => plain && (chord.is("return") || chord.is("space")),
        (Place::List, _) => false,
    }
}

/// Whether a key may go to what has the cursor in this window, looked at right before it is sent. `cursor` is what it is sent to, if
/// that is known. Escape closes such a window, whatever has the cursor.
pub(crate) fn may_press(
    s: &Session,
    window: isize,
    cursor: Option<isize>,
    chord: &Chord,
    until: Moment,
) -> Result<(), No> {
    if chord.is("escape") && !chord.commands() && !chord.alt && !chord.shift {
        return Ok(());
    }
    let (open, top) = (open(&s.windows()), desk::root(window));
    if !open.contains(&top) {
        return if over(top, &open) { Err(No::Cannot(NOT_NOW)) } else { Ok(()) };
    }
    let cursor = cursor.or_else(|| desk::focus_of(top)).ok_or(No::Cannot(NOT_NOW))?;
    if goes(place(cursor, until), chord) { Ok(()) } else { Err(No::Cannot(KEYS)) }
}

#[cfg(test)]
#[path = "../tests/unit/panels.rs"]
mod tests;
