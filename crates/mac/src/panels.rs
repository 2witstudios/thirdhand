//! The system's windows for opening and saving files, and what isn't used in them from here. A file's name takes text, which renames
//! the file, and so does a menu there; what has the cursor while a name is written needn't say that it is one. So everything is
//! left alone but what is known, by the names that macOS gives its parts and never by what they are called.

use std::collections::HashSet;
use std::sync::LazyLock;

use engine::chord::{Chord, Stays};
use engine::hands::Moment;
use engine::view::{Control, Id, Role};

use crate::act::No;
use crate::asking::FIELDS;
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

fn in_a_row(all: &[Around]) -> bool {
    all.iter().any(|a| matches!(&*a.role, "AXRow" | "AXCell"))
}

/// Whether what has all that around it is the name of a file that is there.
fn is_a_name(all: &[Around]) -> bool {
    let Some(first) = all.first() else { return false };
    if first.id == RENAMES {
        return true;
    }
    let window = all.iter().position(|a| WINDOWS.contains(&&*a.role)).filter(|at| is_one(&all[*at].id));
    // In columns no row need be around a name.
    let listed = |a: &Around| FIELDS.contains(&&*first.role) && LISTS.contains(&&*a.role);
    window.is_some_and(|at| in_a_row(&all[..at]) || all[..at].iter().any(listed))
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

/// Whether it could be one, where what is around it can't all be told.
fn may_be_a_name(all: &[Around]) -> bool {
    let Some(first) = all.first() else { return true };
    let own = first.subrole == SEARCHES || first.id == SAVED_AS;
    first.role.is_empty() || FIELDS.contains(&&*first.role) && (!own || in_a_row(all))
}

/// Whether this goes to what has the cursor, looked at right now. `page` is whether that is in a page.
pub(crate) fn may_go(s: &Session, el: Option<&El>, page: bool, sent: Sent, until: Moment) -> Result<(), No> {
    let near = surrounds(s, el, page, until)?;
    let why = if near.whole { refused(&near.all, sent) } else { Some(NOT_NOW) };
    let why = why.filter(|_| !near.free);
    why.map_or(Ok(()), |why| Err(No::Cannot(why)))
}

/// Whether a text or a click may take the cursor from what has it: the name of a file that is being written could be taken as it stands.
pub(crate) fn may_leave(s: &Session, text: bool, until: Moment) -> Result<(), No> {
    let cursor = s.cursor(until);
    let el = cursor.as_ref().ok().and_then(Option::as_ref);
    let up = |el: &El| el.get("AXParent", until).ok()?.element();
    let is_page = |el: El| el.get("AXRole", until).is_ok_and(|role| role.text() == "AXWebArea");
    let page = std::iter::successors(el.cloned(), up).take(DEEP).any(is_page);
    let near = surrounds(s, el, page, until)?;
    leaves(&near, cursor.map(|el| el.is_some()), text)
}

/// The same once that is known. `has` is whether anything has the cursor.
fn leaves(near: &Near, has: Result<bool, No>, text: bool) -> Result<(), No> {
    let why = match has {
        _ if near.free => None,
        Err(no) => return Err(no),
        // A click goes: else an agent couldn't close such a window.
        Ok(false) => text.then_some(NOT_NOW),
        Ok(true) if is_a_name(&near.all) => Some(HALF),
        Ok(true) if near.whole && !near.all.is_empty() => None,
        Ok(true) => (text || may_be_a_name(&near.all)).then_some(NOT_NOW),
    };
    why.map_or(Ok(()), |why| Err(No::Cannot(why)))
}

/// What is around something, itself first.
struct Near {
    all: Vec<Around>,
    /// No such window is open, so it is free for anything.
    free: bool,
    /// All of it could be told, up to the app.
    whole: bool,
}

fn surrounds(s: &Session, el: Option<&El>, page: bool, until: Moment) -> Result<Near, No> {
    static ASKED: LazyLock<Names> =
        LazyLock::new(|| Names::new(&["AXRole", "AXSubrole", "AXIdentifier", "AXParent"]));
    let of = |el: &El, name| el.get(name, until).map(|all| all.elements());
    let window = |w: &El| a_window(about(Some(w.clone()), until)?);
    let what = |w: &El| window(w).map(|[role, _, id]| (WINDOWS.contains(&&*role), is_one(&id)));
    let open = there(of(&s.app, "AXWindows"), |w| of(w, "AXChildren"), what)?;
    let under = below(&open, |w| {
        let on = w.get("AXParent", until).ok()?.element()?;
        let [role, subrole, _] = window(&on).ok()?;
        (!role.is_empty()).then(|| (on, role == "AXApplication" || ordinary(&role, &subrole)))
    });
    // A page can be deeper than is looked, and says at once which window it is in.
    let mut at = if page { el.and_then(|el| el.get("AXWindow", until).ok()?.element()) } else { el.cloned() };
    let mut all: Vec<Around> = Vec::new();
    while let Some(el) = &at {
        let told = match el.ask(&ASKED, until) {
            Err(Lost::Unclear) => Vec::new(),
            // Where none is open many can't say what they are in.
            Err(Lost::Gone | Lost::Nothing) if open.is_empty() => Vec::new(),
            told => told?,
        };
        let ([role, subrole, id, parent], ..DEEP) = (&told[..], all.len()) else { break };
        let [role, subrole, id] = [role, subrole, id].map(Value::text);
        // One that doesn't say what it hangs on can hang on this.
        let holds = under.as_ref().is_none_or(|under| under.contains(el));
        all.push(Around { role, subrole, id, holds });
        if told.iter().any(Value::unclear) {
            break;
        }
        at = parent.element();
    }
    // In Finder the field for a name is anybody's to use.
    let free = open.is_empty() && !within(&all, !page && !s.is_finder());
    Ok(Near { all, free, whole: at.is_none() })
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

/// What isn't used of all these, as a read tells them. A part that can't say what it is costs nobody the rest. `about` is its role, its kind and the name it has from macOS.
pub(crate) fn withheld(
    controls: &mut [Control],
    about: impl Fn(&Control) -> Result<[Option<String>; 3], Lost>,
) -> Result<Vec<(Id, &'static str)>, Lost> {
    let mut found: Vec<Id> = Vec::new();
    let mut open = false;
    let mut i = 0;
    while let Some(c) = controls.get(i) {
        i += 1;
        if c.in_page() || !matches!(c.role, Role::Window | Role::Dialog) {
            continue;
        }
        let [_, _, Some(id)] = about(c)? else { return Err(Lost::Late) };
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
                    let [role, subrole, id] = about(c)?.map(Option::unwrap_or_default);
                    let named = BUTTONS.contains(&&*id) || saves && id == SAVED_AS;
                    named || subrole == SEARCHES || LISTS.contains(&&*role)
                }
            };
            found.extend((!known).then_some(c.id));
        }
    }
    // A menu that isn't a control's own, and the field that it brings up.
    for c in controls.iter().filter(|c| open && !c.in_page()) {
        if c.role == Role::MenuItem
            || c.role == Role::Field && about(c)?[2].as_deref().is_none_or(|id| id == RENAMES)
        {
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

/// What it says of its role, its kind and its name, each nothing where it couldn't say.
pub(crate) fn about(el: Option<El>, until: Moment) -> Result<[Option<String>; 3], Lost> {
    static ASKED: LazyLock<Names> = LazyLock::new(|| Names::new(&["AXRole", "AXSubrole", "AXIdentifier"]));
    // Trial only: which part can't say what it is, and how it was before the mend.
    let (who, from) = (el.clone(), clock::now());
    let all = el.map_or(Err(Lost::Gone), |el| el.ask(&ASKED, until));
    let unclear = match &all {
        Ok(told) => told.iter().any(Value::unclear),
        Err(lost) => *lost != Lost::Gone,
    };
    if let Some(el) = who.filter(|_| unclear) {
        let one = |name| el.get(name, until).map_or_else(|e| format!("{e:?}"), |v| v.text());
        let each = ["AXRole", "AXSubrole", "AXIdentifier", "AXRoleDescription", "AXDescription"].map(one);
        let up = el.get("AXParent", until).ok().and_then(|v| v.element());
        let up = up.map(|up| up.get("AXRole", until).map_or_else(|e| format!("{e:?}"), |v| v.text()));
        clock::trace(&format!(
            "UNCLEAR part after {:?}, at once: {:?}, asked one by one: {each:?}, in {up:?}",
            clock::now().since(from),
            all.as_ref().map(|told| told.iter().map(Value::unclear).collect::<Vec<_>>())
        ));
        if clock::old() && all.as_ref().is_ok_and(|told| told.last().is_some_and(Value::unclear)) {
            return Err(Lost::Late);
        }
    }
    said(all.map(|all| all.iter().map(|v| (!v.unclear()).then(|| v.text())).collect()))
}

/// One that is gone by now is none that is known.
fn said(answer: Result<Vec<Option<String>>, Lost>) -> Result<[Option<String>; 3], Lost> {
    match answer {
        Err(Lost::Gone | Lost::Nothing) => Ok([const { Some(String::new()) }; 3]),
        Err(Lost::Unclear) => Ok([const { None }; 3]),
        all => all?.try_into().map_err(|_| Lost::Late),
    }
}

/// The same of what may be a window. Unless it is known to be none it has to say which: rather late than taken for another than it is.
fn a_window(told: [Option<String>; 3]) -> Result<[String; 3], Lost> {
    let [Some(role), subrole, id] = told else { return Err(Lost::Late) };
    let none = !role.is_empty() && !WINDOWS.contains(&&*role);
    let id = id.or(none.then(String::new)).ok_or(Lost::Late)?;
    Ok([role, subrole.unwrap_or_default(), id])
}

#[cfg(test)]
#[path = "../tests/unit/panels.rs"]
mod tests;
