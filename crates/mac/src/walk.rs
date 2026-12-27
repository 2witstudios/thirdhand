//! What of an app's windows is worth telling, in reading order. Knows nothing of Accessibility: it is told
//! what each thing says of itself, so its rules are tested on windows that aren't real.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use hands::{Control, Id, Role, Scope, Tick};

use crate::ax::Lost;

/// The most things to look at in one read. Beyond that the view is cut.
const MOST: usize = 4000;
/// The most rows of one table.
const ROWS: usize = 300;
const DEEPEST: usize = 60;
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
}

/// What is kept of an app between reads.
pub(crate) struct Kept<E> {
    ids: HashMap<(E, bool), Id>,
    next: u64,
    /// What the rows of its tables held when they were last read.
    rows: HashMap<E, Vec<Control>>,
    /// The control whose options were asked for. Apps go on listing them after they are closed.
    pub(crate) unfolded: Option<Id>,
}

impl<E: Clone + Eq + Hash> Kept<E> {
    pub(crate) fn new() -> Self {
        Kept { ids: HashMap::new(), next: 1, rows: HashMap::new(), unfolded: None }
    }

    /// Its number, for as long as it lives. `note` is for what we say about it ourselves.
    pub(crate) fn id(&mut self, el: &E, note: bool) -> Id {
        let next = &mut self.next;
        *self.ids.entry((el.clone(), note)).or_insert_with(|| {
            *next += 1;
            Id(*next - 1)
        })
    }

    /// Forgets what wasn't in the last read, once that is more than twice what was: apps make and drop
    /// things all day.
    fn tidy(&mut self, controls: &[Control]) {
        if self.ids.len() > 2 * controls.len() + 1000 {
            let there: HashSet<Id> = controls.iter().map(|c| c.id).collect();
            self.ids.retain(|_, id| there.contains(id));
        }
    }
}

/// Reads these windows. Says too whether some of it was left out.
pub(crate) fn read<T: Tree>(
    tree: &T,
    kept: &mut Kept<T::El>,
    windows: &[T::El],
    scope: Scope,
) -> Result<(Vec<Control>, bool), Lost> {
    if scope == Scope::Whole {
        kept.rows.clear();
    }
    let mut walk = Walk { tree, kept, scope, seen: 0, out: Vec::new() };
    for w in windows {
        walk.go(w, &Place::default())?;
    }
    let (out, cut) = (walk.out, walk.seen >= MOST);
    kept.tidy(&out);
    Ok((out, cut))
}

/// Where in the window something is.
#[derive(Clone, Default)]
struct Place {
    depth: usize,
    /// How many of what it is in are told.
    told: u8,
    /// The name of the control this is in, so that its own words aren't said twice.
    under: String,
    page: bool,
    parent: String,
    of: Option<Id>,
}

struct Walk<'a, T: Tree> {
    tree: &'a T,
    kept: &'a mut Kept<T::El>,
    scope: Scope,
    seen: usize,
    out: Vec<Control>,
}

impl<T: Tree> Walk<'_, T> {
    fn go(&mut self, el: &T::El, at: &Place) -> Result<(), Lost> {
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
        let page = at.page || f.role == "AXWebArea";
        // Chrome calls the options of a page's own list plain text. An ordinary list has its text in items.
        if page && f.role == "AXStaticText" && at.parent == "AXList" {
            f.role = "AXOption".into();
        }
        let table = if matches!(f.role.as_str(), "AXTable" | "AXOutline") {
            self.rows(el, &mut f, at)?
        } else {
            None
        };
        let unfolded = at.of.is_some() && at.of == self.kept.unfolded;
        // A page's own menus are there only while they show.
        if f.role == "AXMenu" && !unfolded && (!page || at.parent == "AXPopUpButton") {
            return Ok(());
        }
        let mut c = control(&f, page, at);
        if c.role == Role::Text && !at.under.is_empty() && at.under.contains(c.words()) {
            return Ok(());
        }
        let told = c.role.acts() || !c.label.is_empty() || (c.role == Role::Text && !c.value.is_empty());
        let first = self.out.len();
        c.id = self.kept.id(el, false);
        let named = !c.label.is_empty() && (c.role.acts() || c.role == Role::Heading);
        let inside = Place {
            depth: at.depth + 1,
            told: at.told.saturating_add(u8::from(told)),
            under: if named { c.label.clone() } else { at.under.clone() },
            page,
            parent: std::mem::take(&mut f.role),
            of: if c.role.unfolds() { Some(c.id) } else { at.of },
        };
        let nameless = told && c.role.acts() && c.label.is_empty() && c.value.is_empty();
        if told {
            self.out.push(c);
        }
        if matches!(inside.parent.as_str(), "AXMenuBar" | "AXScrollBar") {
            return Ok(());
        }
        for child in &f.children {
            let Some(in_view) = &table else {
                self.go(child, &inside)?;
                continue;
            };
            let was = self.kept.rows.get(child).filter(|_| self.scope == Scope::Visible);
            if let Some(was) = was.filter(|_| !in_view.contains(child)) {
                self.out.extend_from_slice(was);
                continue;
            }
            let from = self.out.len();
            self.go(child, &inside)?;
            self.kept.rows.insert(child.clone(), self.out[from..].to_vec());
        }
        if nameless {
            self.name_by_words(first);
        }
        Ok(())
    }

    /// Takes a table's rows for its children, those out of view included: paging through a list costs an
    /// agent a turn a page. Gives those in view.
    fn rows(&mut self, el: &T::El, f: &mut Facts<T::El>, at: &Place) -> Result<Option<HashSet<T::El>>, Lost> {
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
            self.out.push(Control {
                id: self.kept.id(el, true),
                role: Role::Text,
                value: format!("table of {all} rows; these are {} to {to}", from + 1),
                page: at.page,
                depth: at.told,
                ..Control::default()
            });
        }
        Ok(Some(view.into_iter().collect()))
    }

    /// A row has no name of its own: the words inside it are one. Said once is enough, if they are few.
    fn name_by_words(&mut self, at: usize) {
        let words: Vec<&str> = self.out[at + 1..]
            .iter()
            .filter(|c| !c.secure)
            .map(Control::words)
            .filter(|w| !w.is_empty())
            .collect();
        let few = words.len() <= WORDS;
        let name = words[..words.len().min(WORDS)].join(" · ");
        if name.is_empty() {
            return;
        }
        self.out[at].label = name;
        if few {
            let mut n = 0;
            self.out.retain(|c| {
                n += 1;
                n <= at + 1 || c.role != Role::Text
            });
        }
    }
}

/// What something is to an agent. Its number comes later.
fn control<E>(f: &Facts<E>, page: bool, at: &Place) -> Control {
    let role = role(&f.role, &f.subrole, at);
    // A field that can't say whether it holds a secret is taken to.
    let secure = f.subrole == "AXSecureTextField" || (f.unclear && role.writes());
    let ticked = || match f.value.as_str() {
        "1" => Tick::On,
        "0" => Tick::Off,
        _ => Tick::Mixed,
    };
    let tick = matches!(role, Role::Checkbox | Role::Switch | Role::Radio | Role::Disclosure).then(ticked);
    // A heading's value is its level, and a tab's says whether it is chosen.
    let holds = !secure && tick.is_none() && !matches!(role, Role::Heading | Role::Tab);
    let mut value = if holds { f.value.clone() } else { String::new() };
    let mut label = f.label.clone();
    if label.is_empty() {
        // Named only by what they are.
        label = match f.subrole.as_str() {
            "AXCloseButton" => "close window",
            "AXIncrementArrow" => "increase",
            "AXDecrementArrow" => "decrease",
            _ => "",
        }
        .into();
    }
    // A page gives an option's words as its value.
    if page && label.is_empty() && matches!(role, Role::Option | Role::MenuItem) {
        label = std::mem::take(&mut value);
    }
    Control {
        id: Id(0),
        role,
        label,
        value,
        tick,
        selected: f.selected || (role == Role::Tab && f.value == "1"),
        disabled: f.disabled,
        secure,
        page,
        of: at.of.filter(|_| matches!(role, Role::Option | Role::MenuItem)),
        depth: at.told,
    }
}

fn role(role: &str, subrole: &str, at: &Place) -> Role {
    match (role, subrole) {
        ("AXWindow", "AXDialog" | "AXSystemDialog") | ("AXSheet", _) => Role::Dialog,
        ("AXWindow", _) => Role::Window,
        ("AXStaticText", _) => Role::Text,
        ("AXHeading", _) => Role::Heading,
        ("AXWebArea", _) => Role::Page,
        ("AXCheckBox", "AXSwitch") | ("AXSwitch", _) => Role::Switch,
        ("AXCheckBox", _) => Role::Checkbox,
        ("AXRadioButton", "AXTabButton") => Role::Tab,
        ("AXRadioButton", _) => Role::Radio,
        ("AXButton" | "AXColorWell", _) => Role::Button,
        ("AXLink", _) => Role::Link,
        ("AXRow", _) => Role::Row,
        ("AXPopUpButton", _) => Role::Popup,
        ("AXMenuButton", _) => Role::MenuButton,
        // An item of a menu that belongs to a control is one of its options.
        ("AXMenuItem", _) if at.of.is_some() => Role::Option,
        ("AXMenuItem", _) => Role::MenuItem,
        ("AXOption", _) => Role::Option,
        ("AXTextField", _) => Role::Field,
        ("AXTextArea", _) => Role::Area,
        ("AXComboBox", _) => Role::Combo,
        ("AXSlider", _) => Role::Slider,
        ("AXIncrementor", _) => Role::Stepper,
        ("AXDisclosureTriangle", _) => Role::Disclosure,
        ("AXImage", _) => Role::Image,
        _ => Role::Group,
    }
}

#[cfg(test)]
mod tests;
