//! The system's windows for opening and saving files, and what isn't used in them from here. A file's name takes text, which renames
//! the file, and so does a menu there; what has the cursor while a name is written needn't say that it is one. So everything is
//! left alone but what is known, by the names that macOS gives its parts and never by what they are called.

use std::collections::HashSet;
use std::sync::LazyLock;

use engine::chord::{Chord, Stays};
use engine::hands::Moment;
use engine::view::{Control, Id, Role};

use crate::act::No;
use crate::ax::{El, Lost, Names, Value};
use crate::clock;
use crate::session::Session;

const WHY: &str = "A window of the system's for files is open. Only its rows, its search field and the buttons that open, save \
    and cancel are used there, and the name of a file that is being saved: anything else could rename a file or throw it away. \
    So nothing was done.";
const NAME: &str = "it is the name of a file, which could be renamed";
const HALF: &str = "the name of a file is being written there, and this could take it as far as it stands. \
    It has to be finished first";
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
const WINDOWS: [&str; 4] = ["AXWindow", "AXSheet", "AXPopover", "AXDrawer"];
/// An app's window with what stands over it is less high than this.
const SHEETS: usize = 8;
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
    /// Whether such a window hangs on it, or can't say that it doesn't.
    holds: bool,
}

fn is_one(id: &str) -> bool {
    [OPENS, SAVES].contains(&id)
}

fn ordinary(role: &str, subrole: &str) -> bool {
    role == "AXWindow" && subrole == "AXStandardWindow"
}

/// Whether the cursor is in such a window by what is around it, also if the app doesn't tell of one. The field for a name has a window
/// to itself.
fn within(all: &[Around], renames: bool) -> bool {
    renames && all.first().is_some_and(|a| a.id == RENAMES) || all.iter().any(|a| is_one(&a.id))
}

/// Whether what has all that around it is the name of a file that is there.
fn is_a_name(all: &[Around]) -> bool {
    let Some(first) = all.first() else { return false };
    if first.id == RENAMES {
        return true;
    }
    let window = all.iter().position(|a| WINDOWS.contains(&&*a.role)).filter(|at| is_one(&all[*at].id));
    window.is_some_and(|at| all[..at].iter().any(|a| matches!(&*a.role, "AXRow" | "AXCell")))
}

/// Why this doesn't go to what has all that around it, itself first, while such a window is open.
fn refused(all: &[Around], sent: Sent) -> Option<&'static str> {
    // Nobody knows what has the cursor.
    let Some(first) = all.first() else { return Some(NOT_NOW) };
    if is_a_name(all) {
        return Some(NAME);
    }
    let inner = all.iter().position(|a| WINDOWS.contains(&&*a.role));
    let Some(at) = inner else { return Some(NOT_NOW) };
    let window = &all[at];
    if !is_one(&window.id) {
        // Only an app's ordinary window is known to be no part of it.
        let hangs = all[..=at].iter().any(|a| a.holds);
        return (!ordinary(&window.role, &window.subrole) || hangs).then_some(NOT_NOW);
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
    let (all, free) = surrounds(s, el, page, until)?;
    let why = if free { None } else { refused(&all, sent) };
    why.map_or(Ok(()), |why| Err(No::Cannot(why)))
}

/// Whether the cursor may be taken from what has it now. The name of a file that the person is writing could be taken as it stands then.
pub(crate) fn may_leave(s: &Session, until: Moment) -> Result<(), No> {
    let cursor = s.cursor(until).ok().flatten();
    let up = |el: &El| el.get("AXParent", until).ok()?.element();
    let is_page = |el: El| el.get("AXRole", until).is_ok_and(|role| role.text() == "AXWebArea");
    let page = std::iter::successors(cursor.clone(), up).take(DEEP).any(is_page);
    let (all, free) = surrounds(s, cursor.as_ref(), page, until)?;
    let name = || if all.is_empty() { Some(NOT_NOW) } else { is_a_name(&all).then_some(HALF) };
    let why = if free { None } else { name() };
    why.map_or(Ok(()), |why| Err(No::Cannot(why)))
}

/// What is around this, itself first, and whether that is free for anything: no such window is open.
fn surrounds(s: &Session, el: Option<&El>, page: bool, until: Moment) -> Result<(Vec<Around>, bool), No> {
    static ASKED: LazyLock<Names> =
        LazyLock::new(|| Names::new(&["AXRole", "AXSubrole", "AXIdentifier", "AXParent"]));
    let of = |el: &El, name| el.get(name, until).map(|all| all.elements());
    let what =
        |w: &El| about(Some(w.clone()), until).map(|[role, _, id]| (WINDOWS.contains(&&*role), is_one(&id)));
    let open = there(of(&s.app, "AXWindows"), |w| of(w, "AXChildren"), what)?;
    let under = below(&open, |w| {
        let on = w.get("AXParent", until).ok()?.element()?;
        let [role, subrole, _] = about(Some(on.clone()), until).ok()?;
        (!role.is_empty()).then(|| (on, role == "AXApplication" || ordinary(&role, &subrole)))
    });
    // A page can be deeper than is looked, and says at once which window it is in.
    let mut at = if page { el.and_then(|el| el.get("AXWindow", until).ok()?.element()) } else { el.cloned() };
    let mut all: Vec<Around> = Vec::new();
    while let Some(el) = at {
        let told = match el.ask(&ASKED, until) {
            // Where none is open many can't say what they are in.
            Err(Lost::Gone | Lost::Nothing | Lost::Unclear) if open.is_empty() => break,
            told => told?,
        };
        let [role, subrole, id, parent] = &told[..] else { return Err(No::Hung) };
        if all.len() == DEEP || told.iter().any(Value::unclear) {
            if open.is_empty() {
                break;
            }
            return Err(No::Cannot(NOT_NOW));
        }
        let [role, subrole, id] = [role, subrole, id].map(Value::text);
        // One that doesn't say what it hangs on can hang on this.
        let holds = under.as_ref().is_none_or(|under| under.contains(&el));
        all.push(Around { role, subrole, id, holds });
        at = parent.element();
    }
    // In Finder the field for a name is anybody's to use.
    let free = open.is_empty() && !within(&all, !page && !s.is_finder());
    Ok((all, free))
}

/// The same for an item of the menu bar, which works on whatever has the cursor. Many apps can't say what that is, and only where such
/// a window is open does it matter.
pub(crate) fn may_choose(s: &Session, until: Moment) -> Result<(), No> {
    let cursor = s.cursor(until).ok().flatten();
    may_go(s, cursor.as_ref(), false, Sent::Other, until)
}

/// Such windows among an app's windows, the sheets on them and the sheets on those: a browser saves a page as a PDF from over the one
/// that prints. An app that is busy may have one more than it says. `what` is whether it is a window, and whether it is one of these.
fn there<W>(
    windows: Result<Vec<W>, Lost>,
    inside: impl Fn(&W) -> Result<Vec<W>, Lost>,
    what: impl Fn(&W) -> Result<(bool, bool), Lost>,
) -> Result<Vec<W>, No> {
    let known = |lost: &Lost| matches!(lost, Lost::Late | Lost::Refused);
    let mut left = match windows {
        Err(Lost::Nothing) => Vec::new(),
        Err(Lost::Gone | Lost::Unclear) => return Err(No::Changed),
        all => all?,
    };
    let mut found = Vec::new();
    for _ in 0..SHEETS {
        let mut next = Vec::new();
        for w in left {
            // What closes meanwhile is none.
            let (window, one) =
                what(&w).or_else(|lost| if known(&lost) { Err(lost) } else { Ok((false, false)) })?;
            if window {
                next.extend(
                    inside(&w).or_else(|lost| if known(&lost) { Err(lost) } else { Ok(Vec::new()) })?,
                );
            }
            found.extend(one.then_some(w));
        }
        if next.is_empty() {
            return Ok(found);
        }
        left = next;
    }
    // More of them than anybody opens.
    Err(No::Cannot(NOT_NOW))
}

/// All that these windows hang on, or none if one can't say. `on` is what one hangs on, and whether that hangs on nothing more: an
/// app's ordinary window, or the app.
fn below<W: Clone>(open: &[W], on: impl Fn(&W) -> Option<(W, bool)>) -> Option<Vec<W>> {
    let mut found = Vec::new();
    for w in open {
        let (mut at, mut left) = (w.clone(), SHEETS);
        loop {
            let (next, last) = on(&at)?;
            found.push(next.clone());
            if last {
                break;
            }
            left = left.checked_sub(1)?;
            at = next;
        }
    }
    Some(found)
}

/// Rather late than taken for another window than it is.
fn rather_late(lost: Lost) -> Lost {
    if lost == Lost::Unclear { Lost::Late } else { lost }
}

/// One part of such a window that can't say what it is costs nobody the rest: it is none that is known.
fn unknown(lost: Lost) -> Result<[String; 3], Lost> {
    // Trial only: as before the mend.
    if clock::old() {
        return Err(Lost::Late);
    }
    if lost == Lost::Unclear { Ok(Default::default()) } else { Err(lost) }
}

/// What isn't used of all these, as a read tells them. `about` is its role, its kind and the name it has from macOS.
pub(crate) fn withheld(
    controls: &mut [Control],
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
        let [_, _, id] = about(c).map_err(rather_late)?;
        if !is_one(&id) {
            continue;
        }
        open = true;
        let (saves, depth) = (id == SAVES, c.depth);
        // Whatever kind of window it is: a file goes to a website from a dialog alone.
        controls[i - 1].role = Role::Dialog;
        // A dialog over it asks whether to replace a file, and has buttons alone.
        let mut over = None;
        for c in controls[i..].iter().take_while(|o| o.depth > depth) {
            i += 1;
            over = over.filter(|depth| c.depth > *depth).or((c.role == Role::Dialog).then_some(c.depth));
            let known = match c.role {
                role if !role.acts() => true,
                Role::Row | Role::Disclosure => true,
                Role::Popup | Role::Checkbox | Role::Option => saves,
                Role::Button if over.is_some() => saves,
                Role::MenuItem | Role::Image => false,
                _ => {
                    let [role, subrole, id] = about(c).or_else(unknown)?;
                    let named = BUTTONS.contains(&&*id) || saves && id == SAVED_AS;
                    named || subrole == SEARCHES || LISTS.contains(&&*role)
                }
            };
            found.extend((!known).then_some(c.id));
        }
    }
    // A menu that isn't a control's own, and the field that it brings up.
    for c in controls.iter().filter(|c| open && !c.in_page()) {
        let renames = || match about(c) {
            Err(Lost::Unclear) => {
                if clock::old() {
                    Err(Lost::Late)
                } else {
                    Ok(true)
                }
            }
            about => about.map(|[.., id]| id == RENAMES),
        };
        if c.role == Role::MenuItem || c.role == Role::Field && renames()? {
            found.push(c.id);
        }
    }
    Ok(found.into_iter().map(|id| (id, WHY)).collect())
}

/// All of these but what is a row by now. In columns a file is a field with its name, which `files.rs` tells as the row it stands for once
/// it is known what the window shows: a press on it only selects, and nothing is written there.
pub(crate) fn but_rows(all: Vec<(Id, &'static str)>, controls: &[Control]) -> Vec<(Id, &'static str)> {
    let rows: HashSet<Id> = controls.iter().filter(|c| c.role == Role::Row).map(|c| c.id).collect();
    all.into_iter().filter(|(id, _)| !rows.contains(id)).collect()
}

/// What is asked of a window.
fn about(el: Option<El>, until: Moment) -> Result<[String; 3], Lost> {
    part(el, until).map_err(rather_late)
}

/// What is asked of a control. One that is gone by now is none that is known, and one that can't say though there is time is unclear.
pub(crate) fn part(el: Option<El>, until: Moment) -> Result<[String; 3], Lost> {
    static ASKED: LazyLock<Names> = LazyLock::new(|| Names::new(&["AXRole", "AXSubrole", "AXIdentifier"]));
    // Trial only: which part can't say what it is.
    let (who, from) = (el.clone(), clock::now());
    let asked = el.map(|el| el.ask(&ASKED, until));
    if match &asked {
        Some(Ok(told)) => told.iter().any(Value::unclear),
        Some(Err(lost)) => *lost != Lost::Gone,
        None => false,
    } && let Some(el) = who
    {
        let one = |name| el.get(name, until).map_or_else(|e| format!("{e:?}"), |v| v.text());
        let each = ["AXRole", "AXSubrole", "AXIdentifier", "AXRoleDescription", "AXDescription"].map(one);
        let up = el.get("AXParent", until).ok().and_then(|v| v.element());
        let up = up.map(|up| up.get("AXRole", until).map_or_else(|e| format!("{e:?}"), |v| v.text()));
        clock::trace(&format!(
            "UNCLEAR part after {:?}, at once: {:?}, asked one by one: {each:?}, in {up:?}",
            clock::now().since(from),
            asked.as_ref().and_then(|all| all.as_ref().err())
        ));
    }
    let told = match asked {
        Some(Err(Lost::Late)) if !clock::left(until).is_zero() => return Err(Lost::Unclear),
        Some(Err(lost @ (Lost::Late | Lost::Refused))) => return Err(lost),
        Some(Ok(told)) => told,
        _ => return Ok(Default::default()),
    };
    let [role, subrole, id] = &told[..] else { return Err(Lost::Unclear) };
    if id.unclear() { Err(Lost::Unclear) } else { Ok([role, subrole, id].map(Value::text)) }
}

#[cfg(test)]
#[path = "../tests/unit/panels.rs"]
mod tests;
