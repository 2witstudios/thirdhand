//! What of an app's windows is worth telling, in reading order. Knows nothing of Accessibility: it is told
//! what each thing says of itself, so its rules are tested on windows that aren't real.

use std::collections::HashSet;
use std::hash::Hash;
use std::rc::Rc;

use engine::by_words;
use engine::hands::Scope;
use engine::place::Place;
use engine::view::{Control, Id, Role};

use crate::ax::Lost;

mod again;
mod frames;
mod kept;
mod rows;
mod told;
pub(crate) use again::{again, there};
use frames::Whose;
pub(crate) use kept::Kept;
use kept::Said;
pub(crate) use kept::Wrote;
use told::control;

/// The most things to look at in one read. Beyond that the view is cut.
const MOST: usize = 4000;
const DEEPEST: usize = 60;
/// A window with no more things than this is asked about in one question, which keeps its app busy for up to
/// 0.1 s: 3541 things took 0.14 and 0.22 s (`docs/mac.md`).
const SMALL: usize = 1500;

/// What something in a window says of itself, in the platform's words.
#[derive(Clone, Debug, Default)]
pub(crate) struct Facts<E> {
    pub(crate) role: String,
    pub(crate) subrole: String,
    /// Its name, from the best place that has one.
    pub(crate) label: String,
    pub(crate) value: String,
    /// Where a page is from or a link leads, as the browser itself keeps it. Whatever else has one, it is of no use.
    pub(crate) address: String,
    /// Where the text of the page it is in begins, if it says so.
    pub(crate) begins: Vec<u8>,
    pub(crate) disabled: bool,
    pub(crate) selected: bool,
    /// It couldn't say what sort it is, so it may hold a secret.
    pub(crate) unclear: bool,
    /// For a page: whether some of it is still to come.
    pub(crate) loading: bool,
    pub(crate) unread: Unread,
    pub(crate) children: Vec<E>,
}

/// What something has, or may have, and couldn't tell.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Unread {
    pub(crate) name: bool,
    pub(crate) value: bool,
    /// It failed to say what describes it, and said all else, or that it has none.
    pub(crate) fails: bool,
    pub(crate) address: bool,
    /// What is in it.
    pub(crate) inside: bool,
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
    /// Which row of its table this is.
    fn place(&self, row: &Self::El) -> Option<usize>;
    /// Which file of this computer's a row stands for.
    fn file(&self, row: &Self::El) -> Option<String>;
    /// Where the text of the page this is in begins, asked anew. Nothing if it doesn't say.
    fn begins(&self, el: &Self::El) -> Result<Vec<u8>, Lost>;
    /// Whether this page is one of WebKit's.
    fn is_webkit(&self, page: &Self::El) -> Result<bool, Lost>;
    /// Whether this is a page, though it says that it is a group. None if it can't be told.
    fn is_page(&self, group: &Self::El) -> Result<Option<bool>, Lost>;
    /// Asks what sort of window this is and keeps the answer: the rows out of view come next, and can take all the time.
    fn met(&self, window: &Self::El) -> Result<(), Lost>;
    /// What this is in.
    fn parent(&self, el: &Self::El) -> Result<Self::El, Lost>;
}

/// Reads these windows: first all that is in view, then the rows that aren't, since an app may have to
/// build each of those anew for every question. Without the time for them they are told as they were, or
/// counted. Says too whether some of it was left out, and whether a page isn't there whole.
pub(crate) fn read<T: Tree>(
    tree: &T,
    kept: &mut Kept<T::El>,
    windows: &[T::El],
    scope: Scope,
) -> Result<(Vec<Control>, bool, bool), Lost> {
    let mut walk = Walk {
        tree,
        windows,
        kept,
        scope,
        seen: 0,
        cut: false,
        loading: false,
        out: Vec::new(),
        rows: HashSet::new(),
        words: Vec::new(),
        silent: Vec::new(),
        named: false,
        pages: Vec::new(),
    };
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
    let (out, late) = walk.meet().and_then(|()| walk.fill())?;
    let cut = late || walk.cut;
    let (loading, rows) = (walk.loading, walk.rows);
    kept.tidy(&out, &rows);
    Ok((out, cut, loading))
}

/// Whether an agent hears of it at all: of what it can use, of what says something or couldn't say it, and of every
/// dialog, since a click means something else in there. A popover mostly has no name.
fn is_told(c: &Control, unread: bool) -> bool {
    let speaks = matches!(c.role, Role::Text | Role::Heading);
    c.role == Role::Dialog
        || c.role.acts()
        || !c.label.is_empty()
        || speaks && (unread || !c.value.is_empty())
}

fn is_table<E>(f: &Facts<E>) -> bool {
    matches!(f.role.as_str(), "AXTable" | "AXOutline")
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
    /// The address of the page it is in.
    page: Rc<str>,
    /// Which of the walk's pages that is.
    within: Option<usize>,
    parent: String,
    of: Option<Id>,
    /// In a page's list to choose from, which Chrome tells from others by leaving out its sort, or a group in it.
    options: bool,
    /// The button this is in.
    button: Option<Id>,
    /// In a table's row. Tables in there are read with it.
    row: bool,
}

struct Walk<'a, T: Tree> {
    tree: &'a T,
    windows: &'a [T::El],
    kept: &'a mut Kept<T::El>,
    scope: Scope,
    seen: usize,
    /// Whether something was left out because there is too much, or it is too deep.
    cut: bool,
    loading: bool,
    out: Vec<Part<T::El>>,
    /// Every row there is, so that those that are gone aren't kept.
    rows: HashSet<T::El>,
    /// What the row that is being read says so far.
    words: Vec<Said>,
    /// The pictures in that row that failed to say what they are called.
    silent: Vec<Id>,
    /// Whether that has more in it than what buttons and fields say.
    named: bool,
    /// Every page met so far, and every frame.
    pages: Vec<frames::Page<T::El>>,
}

impl<T: Tree> Walk<'_, T> {
    fn go(&mut self, el: &T::El, at: &Spot) -> Result<(), Lost> {
        if self.seen >= MOST || at.depth >= DEEPEST {
            self.cut = true;
            return Ok(());
        }
        self.seen += 1;
        let mut f = match self.tree.facts(el) {
            Err(lost @ (Lost::Late | Lost::Refused)) => return Err(lost),
            Err(Lost::Gone) => return Ok(()),
            // One thing that won't answer doesn't keep the rest from being read. It could be a warning.
            Err(_) => {
                let of = at.button.unwrap_or_else(|| self.kept.id(el, false));
                self.words.push(Said { of, words: None });
                self.unread(el, at, false);
                return Ok(());
            }
            Ok(facts) => facts,
        };
        if matches!(f.subrole.as_str(), "AXMinimizeButton" | "AXZoomButton" | "AXFullScreenButton") {
            return Ok(());
        }
        let table = if is_table(&f) { self.rows(el, &mut f, at)? } else { None };
        self.loading |= f.loading && f.role == "AXWebArea";
        let (c, mut inside) = self.enter(el, &f, at)?;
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
        let unread = f.unread.name || f.unread.value;
        self.says(&c, at, unread);
        if unread && f.unread.fails && c.role == Role::Image {
            self.silent.push(c.id);
        }
        if c.role == Role::Text && !unread && !at.under.is_empty() && at.under.contains(c.words()) {
            return Ok(());
        }
        let (id, told, first) = (c.id, is_told(&c, unread), self.out.len());
        let nameless = told && !unread && c.role.acts() && c.label.is_empty() && c.value.is_empty();
        if told {
            self.out.push(Part::Told(c));
        }
        if matches!(inside.parent.as_str(), "AXMenuBar" | "AXScrollBar") {
            return Ok(());
        }
        // A sheet that is in use is a window of its own and in another one too, and is told once.
        for child in f.children.iter().filter(|child| !self.windows.contains(child)) {
            match &table {
                Some(in_view) if !at.row && !in_view.contains(child) => self.later(child, &inside),
                Some(_) if !at.row => {
                    let row = self.row(child, &inside)?;
                    self.out.extend(row.into_iter().map(Part::Told));
                }
                _ => self.go(child, &inside)?,
            }
        }
        let its = |p: &Part<T::El>| p.told().is_some_and(|o| o.of == Some(id));
        if self.kept.unfolded == Some(id) && !self.out[first..].iter().any(its) {
            for option in self.kept.held.clone() {
                self.go(&option, &inside)?;
            }
        }
        if f.unread.inside {
            self.unread(el, &inside, true);
        }
        if nameless {
            self.name_by_words(first);
        }
        Ok(())
    }

    /// Tells that something here couldn't be read. `note` if it isn't this itself, but what is in it.
    fn unread(&mut self, el: &T::El, at: &Spot, note: bool) {
        let id = self.kept.id(el, note);
        let (place, depth) = (at.place.clone(), at.told);
        self.out.push(Part::Told(Control { id, role: Role::Text, place, depth, ..Control::default() }));
    }

    /// What it is to an agent, and where what is in it is.
    fn enter(&mut self, el: &T::El, f: &Facts<T::El>, at: &Spot) -> Result<(Control, Spot), Lost> {
        let Whose { place, page, within, begins } = self.whose(el, f, at)?;
        // Chrome calls them plain text (run 52098042108).
        let option = place.is_page() && f.role == "AXStaticText" && at.options;
        let role = if option { "AXOption" } else { &f.role };
        let mut c = control(f, if begins { "AXWebArea" } else { role }, &place, at);
        c.id = self.kept.id(el, false);
        let named = !c.label.is_empty() && (c.role.acts() || c.role == Role::Heading);
        let inside = Spot {
            depth: at.depth + 1,
            told: at.told.saturating_add(u8::from(is_told(&c, f.unread.name || f.unread.value))),
            // A popover is in the button that shows it, and says things of its own.
            under: if c.role == Role::Dialog {
                String::new()
            } else if named {
                c.label.clone()
            } else {
                at.under.clone()
            },
            place,
            page,
            within,
            parent: f.role.clone(),
            options: f.role == "AXList" && f.subrole.is_empty() && !f.unclear
                || f.role == "AXGroup" && at.options,
            of: if c.role.unfolds() { Some(c.id) } else { at.of },
            button: at.button.or_else(|| (c.role == Role::Button).then_some(c.id)),
            row: at.row || is_table(f),
        };
        Ok((c, inside))
    }

    /// A row has no name of its own: the words inside it are one. Said once is enough, if they are few.
    fn name_by_words(&mut self, at: usize) {
        // What a dialog in it says is no name for it.
        let dialog = |p: &Part<T::El>| p.told().is_some_and(|c| c.role == Role::Dialog);
        let end = self.out[at..].iter().position(dialog).map_or(self.out.len(), |n| at + n);
        let Some(row) = self.out[at].told().filter(|_| end > at).cloned() else { return };
        let inside = self.out[at + 1..end].iter().filter_map(Part::told);
        let Some((name, all)) = by_words(&row, inside) else { return };
        if let Part::Told(c) = &mut self.out[at] {
            c.label = name;
        }
        if all {
            let mut n = 0;
            self.out.retain(|c| {
                n += 1;
                // One that couldn't be read is no part of the name, and neither is what a frame says.
                let counts =
                    |c: &Control| c.role == Role::Text && c.place == row.place && !c.words().is_empty();
                n <= at + 1 || n > end || !c.told().is_some_and(counts)
            });
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/walk.rs"]
mod tests;
