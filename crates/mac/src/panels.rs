//! The system's windows for opening and saving files, and what isn't used in them from here. A file's name takes text, which renames
//! the file, and so does a menu there; what has the cursor while a name is written needn't say that it is one. So everything is
//! left alone but what is known, by the names that macOS gives its parts and never by what they are called.

use std::sync::LazyLock;

use engine::chord::{Chord, Stays};
use engine::hands::Moment;
use engine::view::{Control, Id, Role};

use crate::act::No;
use crate::ax::{El, Lost, Names, Value};
use crate::session::Session;

const WHY: &str = "A window of the system's for files is open. Only its rows, its search field and the buttons that open, save \
    and cancel are used there, and the name of a file that is being saved: anything else could rename a file or throw it away. \
    So nothing was done.";
const NAME: &str = "it is the name of a file, which could be renamed";
/// Whoever hears it may not know of such a window.
pub(crate) const NOT_NOW: &str =
    "it can't be used now, so nothing was sent. Look again, and use what shows there";
const KEYS: &str =
    "in a window for files this could do what nobody was asked about. Click its rows and buttons instead";

const OPENS: &str = "open-panel";
const SAVES: &str = "save-panel";
/// The two buttons, and the field for the name of a file that is to be saved.
const BUTTONS: [&str; 2] = ["OKButton", "CancelButton"];
const SAVED_AS: &str = "saveAsNameTextField";
const SEARCHES: &str = "AXSearchField";
/// The field that "Rename" in such a window brings up. It is in a small window of its own, which hangs on nothing and says nothing
/// of a file (Safari and Chrome on 15 and 26, run 52432080961).
const RENAMES: &str = "ShrinkToFit Text Field";
/// What shows files.
const LISTS: [&str; 4] = ["AXOutline", "AXTable", "AXList", "AXBrowser"];
/// What is around something in such a window is less than this.
const DEEP: usize = 40;

/// What is to go to whatever has the cursor.
#[derive(Clone, Copy)]
pub(crate) enum Sent {
    /// The cursor, or a text.
    Text,
    /// A key that opens nothing by itself.
    Key(Stays),
    /// All else: other keys, and a menu item.
    Other,
}

impl Sent {
    pub(crate) fn by(chord: &Chord) -> Sent {
        chord.stays().map_or(Sent::Other, Sent::Key)
    }
}

/// One thing around the cursor, from the inside out.
#[derive(Default)]
struct Around {
    role: String,
    subrole: String,
    id: String,
}

/// Why this doesn't go to what has all that around it, itself first, while such a window is open. `hangs` is whether one hangs on
/// the window that this is in.
fn refused(all: &[Around], hangs: bool, sent: Sent) -> Option<&'static str> {
    // Nobody knows what has the cursor.
    let Some(first) = all.first() else { return Some(NOT_NOW) };
    if first.id == RENAMES {
        return Some(NAME);
    }
    let inner =
        all.iter().position(|a| matches!(&*a.role, "AXWindow" | "AXSheet" | "AXPopover" | "AXDrawer"));
    let Some(at) = inner else { return Some(NOT_NOW) };
    let window = &all[at];
    if ![OPENS, SAVES].contains(&&*window.id) {
        // Only an app's ordinary window is known to be no part of it.
        let ordinary = window.role == "AXWindow" && window.subrole == "AXStandardWindow";
        return (!ordinary || hangs).then_some(NOT_NOW);
    }
    if all[..at].iter().any(|a| matches!(&*a.role, "AXRow" | "AXCell")) {
        return Some(NAME);
    }
    let lists = LISTS.contains(&&*first.role);
    let searches = first.subrole == SEARCHES;
    let names = window.id == SAVES && first.id == SAVED_AS;
    let goes = match sent {
        // Return there saves, which is asked about like any other key that nobody can tell.
        _ if names => true,
        Sent::Text | Sent::Key(Stays::Types) => lists || searches,
        Sent::Key(Stays::Moves) => lists || searches || first.role == "AXButton",
        Sent::Key(Stays::Takes) => searches,
        Sent::Other => false,
    };
    (!goes).then_some(KEYS)
}

/// Whether this goes to what has the cursor, looked at right now. `page` is whether that is in a page.
pub(crate) fn may_go(s: &Session, el: Option<&El>, page: bool, sent: Sent, until: Moment) -> Result<(), No> {
    static ASKED: LazyLock<Names> =
        LazyLock::new(|| Names::new(&["AXRole", "AXSubrole", "AXIdentifier", "AXParent"]));
    let of = |el: &El, name| el.get(name, until).map(|all| all.elements());
    let named = |w: &El| w.get("AXIdentifier", until).map(|id| [OPENS, SAVES].contains(&&*id.text()));
    let open = there(of(&s.app, "AXWindows"), |w| of(w, "AXChildren"), named)?;
    // It has a window to itself, so it is looked for also where no window for files is found. In Finder it is anybody's to use.
    let renames = || !s.is_finder() && !page && el.is_some_and(|el| is(el, RENAMES, until));
    if open.is_empty() && !renames() {
        return Ok(());
    }
    // A page can be deeper than is looked, and says at once which window it is in.
    let mut at = if page { el.and_then(|el| el.get("AXWindow", until).ok()?.element()) } else { el.cloned() };
    let (mut all, mut hangs) = (Vec::new(), false);
    while let Some(el) = at {
        let told = el.ask(&ASKED, until)?;
        let [role, subrole, id, parent] = &told[..] else { return Err(No::Hung) };
        if all.len() == DEEP || told.iter().any(Value::unclear) {
            return Err(No::Cannot(NOT_NOW));
        }
        let [role, subrole, id] = [role, subrole, id].map(Value::text);
        all.push(Around { role, subrole, id });
        // One that doesn't say what it hangs on can hang on this.
        let on = |w: &El| w.get("AXParent", until).ok().and_then(|on| on.element());
        hangs = hangs || open.iter().any(|w| on(w).is_none_or(|on| on == el));
        at = parent.element();
    }
    refused(&all, hangs, sent).map_or(Ok(()), |why| Err(No::Cannot(why)))
}

/// The same for an item of the menu bar, which works on whatever has the cursor. Many apps can't say what that is, and only where such
/// a window is open does it matter.
pub(crate) fn may_choose(s: &Session, until: Moment) -> Result<(), No> {
    let cursor = s.cursor(until).ok().flatten();
    may_go(s, cursor.as_ref(), false, Sent::Other, until)
}

/// Such windows among an app's windows and what is in them. An app that is busy may have one more than it says.
fn there<W>(
    windows: Result<Vec<W>, Lost>,
    inside: impl Fn(&W) -> Result<Vec<W>, Lost>,
    named: impl Fn(&W) -> Result<bool, Lost>,
) -> Result<Vec<W>, No> {
    let mut all = match windows {
        Err(Lost::Nothing) => Vec::new(),
        Err(Lost::Gone | Lost::Unclear) => return Err(No::Changed),
        all => all?,
    };
    let known = |lost: &Lost| matches!(lost, Lost::Late | Lost::Refused);
    for at in 0..all.len() {
        all.extend(inside(&all[at]).or_else(|lost| if known(&lost) { Err(lost) } else { Ok(Vec::new()) })?);
    }
    let mut found = Vec::new();
    for w in all {
        if named(&w).or_else(|lost| if known(&lost) { Err(lost) } else { Ok(false) })? {
            found.push(w);
        }
    }
    Ok(found)
}

/// What isn't used of all these, as a read tells them. `about` is its role, its kind and the name it has from macOS.
pub(crate) fn withheld(
    controls: &[Control],
    about: impl Fn(&Control) -> Result<[String; 3], Lost>,
) -> Result<Vec<(Id, &'static str)>, Lost> {
    let mut found: Vec<Id> = Vec::new();
    let mut open = false;
    let mut i = 0;
    while let Some(c) = controls.get(i) {
        i += 1;
        if c.in_page() || !matches!(c.role, Role::Window | Role::Dialog) {
            continue;
        }
        let [_, _, id] = about(c)?;
        if ![OPENS, SAVES].contains(&&*id) {
            continue;
        }
        open = true;
        let saves = id == SAVES;
        // A dialog over it asks whether to replace a file, and has buttons alone.
        let mut over = None;
        for c in controls[i..].iter().take_while(|o| o.depth > c.depth) {
            i += 1;
            over = over.filter(|depth| c.depth > *depth).or((c.role == Role::Dialog).then_some(c.depth));
            let known = match c.role {
                role if !role.acts() => true,
                Role::Row | Role::Disclosure => true,
                Role::Popup | Role::Checkbox | Role::Option => saves,
                Role::Button if over.is_some() => saves,
                Role::MenuItem | Role::Image => false,
                _ => {
                    let [role, subrole, id] = about(c)?;
                    let named = BUTTONS.contains(&&*id) || saves && id == SAVED_AS;
                    named || subrole == SEARCHES || LISTS.contains(&&*role)
                }
            };
            found.extend((!known).then_some(c.id));
        }
    }
    // A menu that isn't a control's own, and the field that it brings up.
    for c in controls.iter().filter(|c| open && !c.in_page()) {
        if c.role == Role::MenuItem || c.role == Role::Field && about(c)?[2] == RENAMES {
            found.push(c.id);
        }
    }
    Ok(found.into_iter().map(|id| (id, WHY)).collect())
}

/// What that asks of a control. One that is gone by now is none that is known.
pub(crate) fn about(el: Option<El>, until: Moment) -> Result<[String; 3], Lost> {
    static ASKED: LazyLock<Names> = LazyLock::new(|| Names::new(&["AXRole", "AXSubrole", "AXIdentifier"]));
    let told = match el.map(|el| el.ask(&ASKED, until)) {
        Some(Err(lost @ (Lost::Late | Lost::Refused))) => return Err(lost),
        Some(Ok(told)) => told,
        _ => return Ok(Default::default()),
    };
    // Rather late than taken for another window than it is.
    let [role, subrole, id] = &told[..] else { return Err(Lost::Late) };
    if id.unclear() { Err(Lost::Late) } else { Ok([role, subrole, id].map(Value::text)) }
}

fn is(el: &El, name: &str, until: Moment) -> bool {
    el.get("AXIdentifier", until).is_ok_and(|id| id.text() == name)
}

#[cfg(test)]
#[path = "../tests/unit/panels.rs"]
mod tests;
