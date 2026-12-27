//! What of an app's windows is worth telling, in reading order. Knows nothing of Accessibility: it is told
//! what each thing says of itself, so its rules are tested on windows that aren't real.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use hands::{Control, Id, Place, Role, Scope};

use crate::ax::Lost;

mod again;
mod told;
pub(crate) use again::again;
use told::{control, slow};

/// The most things to look at in one read. Beyond that the view is cut.
const MOST: usize = 4000;
/// The most rows of one table.
const ROWS: usize = 300;
const DEEPEST: usize = 60;
/// A window with no more things than this is asked about in one question, which keeps its app busy for up to
/// 0.1 s: 3541 things took 0.14 and 0.22 s (`docs/mac.md`).
const SMALL: usize = 1500;
/// More words inside than this don't make a name.
const WORDS: usize = 8;

/// What something in a window says of itself, in the platform's words.
#[derive(Clone, Debug, Default)]
pub(crate) struct Facts<E> {
    pub(crate) role: String,
    pub(crate) subrole: String,
    /// Its name, from the best place that has one.
    pub(crate) label: String,
    pub(crate) value: String,
    /// Where a page is from, as the browser itself keeps it.
    pub(crate) address: String,
    pub(crate) disabled: bool,
    pub(crate) selected: bool,
    /// It couldn't say what sort it is, so it may hold a secret.
    pub(crate) unclear: bool,
    pub(crate) children: Vec<E>,
}

/// A table's rows.
#[derive(Clone, Debug)]
pub(crate) struct Rows<E> {
    pub(crate) all: Vec<E>,
    pub(crate) in_view: Vec<E>,
}

/// Windows to walk through.
pub(crate) trait Tree {
    type El: Clone + Eq + Hash;
    fn facts(&self, el: &Self::El) -> Result<Facts<Self::El>, Lost>;
    fn rows(&self, el: &Self::El) -> Result<Rows<Self::El>, Lost>;
    /// All that is in this is about to be asked for its facts. It is a window, or a row that may be out of view.
    fn ahead(&self, el: &Self::El, window: bool);
    /// What this is in.
    fn parent(&self, el: &Self::El) -> Result<Self::El, Lost>;
}

/// What is kept of an app between reads.
pub(crate) struct Kept<E> {
    ids: HashMap<(E, bool), Id>,
    next: u64,
    /// What the rows of its tables held when they were last read.
    rows: HashMap<E, Vec<Control>>,
    /// Windows that were small when they were last read, with no rows out of view.
    small: HashSet<E>,
    /// The control whose options were asked for. Apps go on listing them after they are closed.
    pub(crate) unfolded: Option<Id>,
}

impl<E: Clone + Eq + Hash> Kept<E> {
    pub(crate) fn new() -> Self {
        Kept { ids: HashMap::new(), next: 1, rows: HashMap::new(), small: HashSet::new(), unfolded: None }
    }

    /// Its number, for as long as it lives. `note` is for what we say about it ourselves.
    pub(crate) fn id(&mut self, el: &E, note: bool) -> Id {
        let next = &mut self.next;
        *self.ids.entry((el.clone(), note)).or_insert_with(|| {
            *next += 1;
            Id(*next - 1)
        })
    }

    /// Throwaway.
    pub(crate) fn sizes(&self) -> String {
        let r: usize = self.rows.values().map(Vec::len).sum();
        format!("ids {} of {}, rows {} with {r}, next {}", self.ids.len(), self.ids.capacity(), self.rows.len(), self.next)
    }

    /// What has this number.
    pub(crate) fn el(&self, id: Id) -> Option<E> {
        self.ids.iter().find(|((_, note), its)| **its == id && !note).map(|((el, _), _)| el.clone())
    }

    /// The window that will probably be asked about in one question at the next read, if it is only one.
    pub(crate) fn next(&self) -> Option<E> {
        let mut small = self.small.iter();
        small.next().filter(|_| small.next().is_none()).cloned()
    }

    /// Forgets what wasn't in the last read, once that is more than twice what was: apps make and drop
    /// things all day.
    fn tidy(&mut self, controls: &[Control], rows: &HashSet<E>) {
        self.rows.retain(|row, _| rows.contains(row));
        if self.ids.len() > 2 * controls.len() + 1000 {
            let there: HashSet<Id> = controls.iter().map(|c| c.id).collect();
            self.ids.retain(|_, id| there.contains(id));
        }
    }
}

/// Reads these windows: first all that is in view, then the rows that aren't, since an app may have to
/// build each of those anew for every question. Without the time for them they are told as they were, or
/// counted. Says too whether some of it was left out.
pub(crate) fn read<T: Tree>(
    tree: &T,
    kept: &mut Kept<T::El>,
    windows: &[T::El],
    scope: Scope,
) -> Result<(Vec<Control>, bool), Lost> {
    let mut walk = Walk { tree, kept, scope, seen: 0, out: Vec::new(), rows: HashSet::new() };
    let small = std::mem::take(&mut walk.kept.small);
    for w in windows {
        if small.contains(w) {
            tree.ahead(w, true);
        }
        let (seen, parts) = (walk.seen, walk.out.len());
        walk.go(w, &Spot::default())?;
        let hidden = walk.out[parts..].iter().any(|p| matches!(p, Part::Later(..)));
        if walk.seen - seen <= SMALL && !hidden {
            walk.kept.small.insert(w.clone());
        }
    }
    let (out, late) = walk.fill()?;
    let cut = late || walk.seen >= MOST;
    let rows = walk.rows;
    kept.tidy(&out, &rows);
    Ok((out, cut))
}

/// Whether an agent hears of it at all.
fn is_told(c: &Control) -> bool {
    c.role.acts() || !c.label.is_empty() || (c.role == Role::Text && !c.value.is_empty())
}

/// A part of the view.
enum Part<E> {
    Told(Control),
    /// Rows out of view, still to be read, and where they are.
    Later(Vec<E>, Spot),
}

impl<E> Part<E> {
    fn told(&self) -> Option<&Control> {
        match self {
            Part::Told(c) => Some(c),
            Part::Later(..) => None,
        }
    }
}

/// Where in the window something is.
#[derive(Clone, Default)]
struct Spot {
    depth: usize,
    /// How many of what it is in are told.
    told: u8,
    /// The name of the control this is in, so that its own words aren't said twice.
    under: String,
    /// Whose it is: the app's own, or a website's.
    place: Place,
    parent: String,
    of: Option<Id>,
    /// In a page's list to choose from, which Chrome tells from others by leaving out its sort, or a group in it.
    options: bool,
    /// In a table's row. Tables in there are read with it.
    row: bool,
}

struct Walk<'a, T: Tree> {
    tree: &'a T,
    kept: &'a mut Kept<T::El>,
    scope: Scope,
    seen: usize,
    out: Vec<Part<T::El>>,
    /// Every row there is, so that those that are gone aren't kept.
    rows: HashSet<T::El>,
}

impl<T: Tree> Walk<'_, T> {
    fn go(&mut self, el: &T::El, at: &Spot) -> Result<(), Lost> {
        if self.seen >= MOST || at.depth >= DEEPEST {
            return Ok(());
        }
        self.seen += 1;
        let mut f = match self.tree.facts(el) {
            Err(Lost::Late) => return Err(Lost::Late),
            // One thing that went away or won't answer doesn't keep the rest from being read.
            Err(_) => return Ok(()),
            Ok(facts) => facts,
        };
        if matches!(f.subrole.as_str(), "AXMinimizeButton" | "AXZoomButton" | "AXFullScreenButton") {
            return Ok(());
        }
        let table = if matches!(f.role.as_str(), "AXTable" | "AXOutline") {
            self.rows(el, &mut f, at)?
        } else {
            None
        };
        let (c, mut inside) = self.enter(el, &f, at);
        inside.row = at.row || table.is_some();
        let unfolded = at.of.is_some() && at.of == self.kept.unfolded;
        // A page's own menus are there only while they show.
        if f.role == "AXMenu" && !unfolded && (!inside.place.is_page() || at.parent == "AXPopUpButton") {
            return Ok(());
        }
        // Chrome keeps the chosen option in a shut list, which shows it as its value too.
        if f.role == "AXMenuItem" && !unfolded && at.parent == "AXPopUpButton" {
            return Ok(());
        }
        if c.role == Role::Text && !at.under.is_empty() && at.under.contains(c.words()) {
            return Ok(());
        }
        let (told, first) = (is_told(&c), self.out.len());
        let nameless = told && c.role.acts() && c.label.is_empty() && c.value.is_empty();
        if told {
            self.out.push(Part::Told(c));
        }
        if matches!(inside.parent.as_str(), "AXMenuBar" | "AXScrollBar") {
            return Ok(());
        }
        for child in &f.children {
            match &table {
                Some(in_view) if !at.row && !in_view.contains(child) => self.later(child, &inside),
                Some(_) if !at.row => {
                    let row = self.row(child, &inside)?;
                    self.out.extend(row.into_iter().map(Part::Told));
                }
                _ => self.go(child, &inside)?,
            }
        }
        if nameless {
            self.name_by_words(first);
        }
        Ok(())
    }

    /// What it is to an agent, and where what is in it is.
    fn enter(&mut self, el: &T::El, f: &Facts<T::El>, at: &Spot) -> (Control, Spot) {
        // A frame is a page in a page.
        let place = match f.role.as_str() {
            "AXWebArea" => Place::page(&f.address, Some(&at.place)),
            _ => at.place.clone(),
        };
        // Chrome calls them plain text (run 52098042108).
        let option = place.is_page() && f.role == "AXStaticText" && at.options;
        let mut c = control(f, if option { "AXOption" } else { &f.role }, &place, at);
        c.id = self.kept.id(el, false);
        let named = !c.label.is_empty() && (c.role.acts() || c.role == Role::Heading);
        let inside = Spot {
            depth: at.depth + 1,
            told: at.told.saturating_add(u8::from(is_told(&c))),
            under: if named { c.label.clone() } else { at.under.clone() },
            place,
            parent: f.role.clone(),
            options: f.role == "AXList" && f.subrole.is_empty() && !f.unclear
                || f.role == "AXGroup" && at.options,
            of: if c.role.unfolds() { Some(c.id) } else { at.of },
            row: at.row || matches!(f.role.as_str(), "AXTable" | "AXOutline"),
        };
        (c, inside)
    }

    /// Puts off a row that is out of view.
    fn later(&mut self, row: &T::El, at: &Spot) {
        match self.out.last_mut() {
            Some(Part::Later(rows, _)) => rows.push(row.clone()),
            _ => self.out.push(Part::Later(vec![row.clone()], at.clone())),
        }
    }

    /// What a row holds, which is kept too.
    fn row(&mut self, row: &T::El, at: &Spot) -> Result<Vec<Control>, Lost> {
        let before = std::mem::take(&mut self.out);
        let done = self.go(row, at);
        let held = std::mem::replace(&mut self.out, before);
        done?;
        let held: Vec<Control> = held.iter().filter_map(Part::told).cloned().collect();
        self.kept.rows.insert(row.clone(), held.clone());
        Ok(held)
    }

    /// Reads what was put off, as far as the time goes. Says too whether that was too short.
    fn fill(&mut self) -> Result<(Vec<Control>, bool), Lost> {
        let (mut out, mut late) = (Vec::new(), false);
        for part in std::mem::take(&mut self.out) {
            let (rows, at) = match part {
                Part::Told(c) => {
                    out.push(c);
                    continue;
                }
                Part::Later(rows, at) => (rows, at),
            };
            let (mut old, mut missing) = (0, 0);
            for row in &rows {
                let was = self.kept.rows.get(row);
                if let Some(was) = was.filter(|_| self.scope == Scope::Visible) {
                    out.extend_from_slice(was);
                    continue;
                }
                if !late {
                    self.tree.ahead(row, false);
                    match self.row(row, &at) {
                        Err(Lost::Late) => late = true,
                        Err(lost) => return Err(lost),
                        Ok(held) => {
                            out.extend(held);
                            continue;
                        }
                    }
                }
                match self.kept.rows.get(row) {
                    Some(was) => {
                        old += 1;
                        out.extend_from_slice(was);
                    }
                    None => missing += 1,
                }
            }
            if old + missing > 0 {
                out.push(Control {
                    id: self.kept.id(&rows[0], true),
                    role: Role::Text,
                    value: slow(old, missing),
                    place: at.place.clone(),
                    depth: at.told,
                    ..Control::default()
                });
            }
        }
        Ok((out, late))
    }

    /// Takes a table's rows for its children, those out of view included: paging through a list costs an
    /// agent a turn a page. Gives those in view.
    fn rows(&mut self, el: &T::El, f: &mut Facts<T::El>, at: &Spot) -> Result<Option<HashSet<T::El>>, Lost> {
        let Rows { all: rows, in_view: view } = match self.tree.rows(el) {
            Err(Lost::Late) => return Err(Lost::Late),
            // One that has no rows to tell is read like anything else.
            Err(_) => return Ok(None),
            Ok(rows) if rows.all.is_empty() => return Ok(None),
            Ok(rows) => rows,
        };
        let all = rows.len();
        f.children = rows;
        if all > ROWS {
            let from = view.first().and_then(|v| f.children.iter().position(|r| r == v)).unwrap_or(0);
            let to = (from + ROWS).min(all);
            f.children = f.children[from..to].to_vec();
            self.out.push(Part::Told(Control {
                id: self.kept.id(el, true),
                role: Role::Text,
                value: format!("table of {all} rows; these are {} to {to}", from + 1),
                place: at.place.clone(),
                depth: at.told,
                ..Control::default()
            }));
        }
        self.rows.extend(f.children.iter().cloned());
        Ok(Some(view.into_iter().collect()))
    }

    /// A row has no name of its own: the words inside it are one. Said once is enough, if they are few.
    fn name_by_words(&mut self, at: usize) {
        let words: Vec<&str> = self.out[at + 1..]
            .iter()
            .filter_map(Part::told)
            .filter(|c| !c.secure)
            .map(Control::words)
            .filter(|w| !w.is_empty())
            .collect();
        let few = words.len() <= WORDS;
        let name = words[..words.len().min(WORDS)].join(" · ");
        if name.is_empty() {
            return;
        }
        if let Part::Told(c) = &mut self.out[at] {
            c.label = name;
        }
        if few {
            let mut n = 0;
            self.out.retain(|c| {
                n += 1;
                n <= at + 1 || c.told().is_none_or(|c| c.role != Role::Text)
            });
        }
    }
}

#[cfg(test)]
mod tests;
