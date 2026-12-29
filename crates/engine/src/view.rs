//! What a window shows: its controls, in reading order, and the text an agent sees of them.

use std::fmt::Write;
use std::sync::Arc;

pub use crate::handing::{Asked, COMES, FileWindow};
use crate::hands::Moment;
use crate::place::{Page, Place, Site};
use crate::text::{begun, long};

/// What was read of an app's windows at one time.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct View {
    /// When reading began. Everything here is at least this fresh.
    pub at: Moment,
    /// Every control worth telling, the window in use first.
    pub controls: Vec<Control>,
    /// The control with the cursor, or the window or dialog if the app names no other. If one has it that isn't among
    /// `controls`, an id that isn't there. Nothing if the app doesn't say. Text goes only to a control.
    pub focus: Option<Id>,
    /// The button that Return presses.
    pub default: Option<Id>,
    /// The files open in its windows.
    pub files: Vec<File>,
    /// The system's own windows for opening files that are open.
    pub file_windows: Vec<FileWindow>,
    /// What isn't used from here, and why: in the system's window for files, all but what is known to rename none and to put
    /// none into the Trash. No rule allows it, and nobody is asked.
    pub withheld: Vec<(Id, &'static str)>,
    /// Whether some controls were left out because there were too many.
    pub cut: bool,
    /// Whether a page isn't there yet, or not all of it: the browser says that it is still loading, or shows no page
    /// where there will be one.
    pub loading: bool,
    /// The windows that should hold a page and have none to read, and aren't waited for. With a reason, in our own words, it may be old.
    pub pageless: Vec<(Id, Option<&'static str>)>,
    /// What to use instead of this browser, if its pages are never told here: a new tab in it doesn't help either.
    pub instead: Option<&'static str>,
}

/// A control for as long as it lives, whatever it shows. The platform's own number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
pub struct Id(pub u64);

/// A file open in a window.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct File {
    /// Where it is.
    pub path: String,
    /// When it was last written.
    pub written: Moment,
}

/// A control, or a piece of text.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Control {
    /// Which one it is.
    pub id: Id,
    /// What sort it is.
    pub role: Role,
    /// Its name. For a row without one, the words in it.
    pub label: String,
    /// What it holds. Empty for a password field.
    pub value: String,
    /// On or off, for controls that are. [`Tick::Mixed`] is neither.
    pub tick: Option<Tick>,
    /// Whether it is the chosen one among others.
    pub selected: bool,
    /// Whether the app has switched it off.
    pub disabled: bool,
    /// Whether it holds a secret. Also when the platform couldn't ask.
    pub secure: bool,
    /// Whether it is in the app's own window or on a website, and on which. The page's whole address goes
    /// nowhere else, neither into its label nor its value: it can have a password in it.
    pub place: Place,
    /// For a link: whose page its address leads to, or that it is an app's, by [`Site::linked`]. [`Site::Untold`] if it has an address that couldn't
    /// be read; nothing if it has none, or the platform never reads them.
    pub leads: Option<Site>,
    /// The control whose list this option belongs to.
    pub of: Option<Id>,
    /// How far inside other controls it is.
    pub depth: u8,
}

/// The state of a checkbox, switch or radio button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(missing_docs)]
pub enum Tick {
    On,
    Off,
    Mixed,
}

/// The sorts of control. A platform puts each of its own under the nearest of these.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[allow(missing_docs)]
pub enum Role {
    Window,
    Dialog,
    #[default]
    Group,
    /// Something to read. One that couldn't be read is told without a name and a value, and an empty one isn't told.
    Text,
    Heading,
    Page,
    Button,
    Link,
    Checkbox,
    Switch,
    Radio,
    Tab,
    Row,
    Popup,
    MenuButton,
    MenuItem,
    Option,
    Field,
    Area,
    Combo,
    Slider,
    Stepper,
    Disclosure,
    Image,
}

impl Role {
    /// The word an agent sees.
    pub fn word(self) -> &'static str {
        use Role::*;
        match self {
            Window => "window",
            Dialog => "dialog",
            Group => "group",
            Text => "text",
            Heading => "heading",
            Page => "page",
            Button => "button",
            Link => "link",
            Checkbox => "checkbox",
            Switch => "switch",
            Radio => "radiobutton",
            Tab => "tab",
            Row => "row",
            Popup => "popupbutton",
            MenuButton => "menubutton",
            MenuItem => "menuitem",
            Option => "option",
            Field => "textfield",
            Area => "textarea",
            Combo => "combobox",
            Slider => "slider",
            Stepper => "stepper",
            Disclosure => "disclosure",
            Image => "image",
        }
    }

    /// Whether a step can name it.
    pub fn acts(self) -> bool {
        !matches!(self, Role::Window | Role::Dialog | Role::Group | Role::Text | Role::Heading | Role::Page)
    }

    /// Whether it takes text.
    pub fn writes(self) -> bool {
        matches!(self, Role::Field | Role::Area | Role::Combo)
    }

    /// Whether it takes a number.
    pub fn counts(self) -> bool {
        matches!(self, Role::Slider | Role::Stepper)
    }

    /// Whether it has options to choose from.
    pub fn unfolds(self) -> bool {
        matches!(self, Role::Popup | Role::MenuButton)
    }
}

impl Control {
    /// What it says: a piece of text has its words in either place.
    pub fn words(&self) -> &str {
        if self.value.is_empty() { &self.label } else { &self.value }
    }

    /// Whether it is on, to be put behind its name.
    pub(crate) fn state(&self) -> &'static str {
        match self.tick {
            Some(Tick::On) => " on",
            Some(Tick::Off) => " off",
            Some(Tick::Mixed) => " mixed",
            None => "",
        }
    }

    /// Whether it is part of a web page.
    pub fn in_page(&self) -> bool {
        self.place.is_page()
    }

    /// Whose page a link leads to. Nothing for one to an app, which is judged like one without an address.
    pub(crate) fn website(&self) -> Option<&Site> {
        self.leads.as_ref().filter(|to| **to != Site::App)
    }

    /// Whether it is a link that is known to lead to the website it stands on.
    pub(crate) fn stays(&self) -> bool {
        self.leads.as_ref().is_some_and(|to| *to != Site::Untold && self.place.sites().first() == Some(&to))
    }

    /// Whether it says something, rather than being something to use.
    pub fn speaks(&self) -> bool {
        !self.secure && matches!(self.role, Role::Text | Role::Heading | Role::Dialog)
    }

    /// Whether its line has only the beginning of what it says.
    pub(crate) fn is_cut(&self) -> bool {
        long(&self.label) || !self.secure && long(&self.value)
    }

    /// Its line, without the ref: `checkbox "Newsletter" on`.
    pub fn line(&self) -> String {
        let mut s = self.role.word().to_owned();
        if !self.label.is_empty() {
            let _ = write!(s, " {}", begun(&self.label));
        }
        if self.secure {
            s.push_str(" (password)");
        } else if !self.value.is_empty() && self.value != self.label {
            let equals = if self.role == Role::Text && self.label.is_empty() { "" } else { "= " };
            let _ = write!(s, " {equals}{}", begun(&self.value));
        }
        if self.role == Role::Page
            && let Some(site) = self.place.sites().first()
        {
            let _ = write!(s, " on {site}");
        }
        s.push_str(self.state());
        if self.disabled {
            s.push_str(" disabled");
        }
        if self.selected {
            s.push_str(" selected");
        }
        s
    }
}

impl View {
    /// The same, with the browser's tools for developers put where the page is that they show: the one beside them
    /// in their window. In a window of their own, or beside two, nobody can tell which.
    pub(crate) fn settled(mut self) -> View {
        self.drop_empty();
        let tools = |c: &Control| c.place.sites().contains(&&Site::Tools);
        let (partial, pageless) = (self.partial(), self.without_page());
        for window in self.controls.chunk_by_mut(|_, next| next.depth > 0) {
            if !window.iter().any(tools) {
                continue;
            }
            let pages =
                window.iter().filter(|c| !tools(c)).filter_map(|c| c.place.pages().into_iter().next());
            let mut pages: Vec<Place> = pages.collect();
            pages.dedup();
            // They show what is in the frames of the page as well, so they are as much in each of those.
            let page = if let [page] = &pages[..] { Some(page.clone()) } else { None };
            let shown = window.iter().filter(|c| !tools(c)).flat_map(|c| c.place.sites());
            let whole = !partial && !pageless.contains(&window[0].id);
            let page = page.filter(|_| whole).map(|page| shown.fold(page, Place::holding));
            let page = if let Some(Place::Page(page)) = page { Some(page) } else { None };
            window.iter_mut().for_each(|c| c.place = c.place.watching(page.as_ref()));
        }
        self
    }

    /// Leaves out every page that can't be told and shows nothing itself. A browser can keep one beside each page, or
    /// around it; there is nothing in it to hear or to use, and it says nothing of the page that is there.
    fn drop_empty(&mut self) {
        let shows = |c: &Control| {
            let frame = matches!(c.role, Role::Page | Role::Group);
            !frame
                || self.focus == Some(c.id)
                || c.role == Role::Group && !(c.label.is_empty() && c.value.is_empty())
        };
        let mut gone: Vec<Arc<Page>> = Vec::new();
        for place in self.controls.iter().flat_map(|c| c.place.pages()) {
            if let Place::Page(page) = &place
                && page.site == Site::Untold
                && !gone.contains(page)
                && !self.controls.iter().any(|c| c.place == place && shows(c))
            {
                gone.push(Arc::clone(page));
            }
        }
        // What wasn't read may be in it.
        if gone.is_empty() || self.partial() {
            return;
        }
        let within = |c: &Control| matches!(&c.place, Place::Page(page) if gone.contains(page));
        // Where it is the only page of its window, whatever is pressed there goes to it. One that is missing there may be it.
        let (mut kept, pageless) = (Vec::new(), self.without_page());
        for window in self.controls.chunk_by(|_, next| next.depth > 0) {
            let within = |c: &Control| !pageless.contains(&window[0].id) && within(c);
            let others = window.iter().any(|c| c.in_page() && !within(c));
            // Which ones go is settled first: without the empty one around it, a page can be called just as that one was.
            let at = |c: Control| if within(&c) { c } else { Control { place: c.place.without(&gone), ..c } };
            kept.extend(window.iter().filter(|c| c.depth == 0 || !others || !within(c)).cloned().map(at));
        }
        self.controls = kept;
    }

    /// The control with this number.
    pub fn get(&self, id: Id) -> Option<&Control> {
        self.controls.iter().find(|c| c.id == id)
    }

    /// The options showing for a control.
    pub fn options(&self, of: Id) -> impl Iterator<Item = &Control> {
        self.controls.iter().filter(move |c| c.of == Some(of))
    }

    /// Everything the window says in words.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.controls.iter().filter(|c| c.speaks()).map(Control::words).filter(|t| !t.is_empty())
    }

    /// Whether some control shows this text, in capitals or not. Never says what a password field holds.
    pub fn shows(&self, text: &str) -> bool {
        let want = text.to_lowercase();
        let has = |s: &str| s.to_lowercase().contains(&want);
        self.controls.iter().any(|c| !c.secure && (has(&c.label) || has(&c.value)))
    }

    /// Whether the two would look the same to an agent.
    pub fn same(&self, other: &View) -> bool {
        self.files == other.files && self.controls == other.controls
    }

    /// Whether nothing in it is another, whenever it was read.
    pub fn alike(&self, other: &View) -> bool {
        let but_when = |v: &View| (v.focus, v.default, v.cut, v.loading);
        self.same(other) && but_when(self) == but_when(other) && self.pageless == other.pageless
    }

    /// The rows or options of the list this one is in, with what is in them: what follows one another without anything
    /// else in between.
    pub fn list(&self, id: Id) -> &[Control] {
        let Some(at) = self.controls.iter().position(|c| c.id == id) else { return &[] };
        let (depth, role) = (self.controls[at].depth, self.controls[at].role);
        let part = |c: &&Control| c.depth > depth || c.depth == depth && c.role == role;
        let before = self.controls[..at].iter().rev().take_while(part).count();
        let after = self.controls[at..].iter().take_while(part).count();
        &self.controls[at - before..at + after]
    }

    /// What is [`around`](Self::around) this one, without what is in dialogs of its own there.
    pub fn own(&self, id: Id) -> Vec<&Control> {
        let mut inner: Option<u8> = None;
        let mut own = Vec::new();
        for (i, c) in self.around(id).iter().enumerate() {
            if inner.is_some_and(|depth| c.depth > depth) {
                continue;
            }
            inner = (i > 0 && c.role == Role::Dialog).then_some(c.depth);
            if inner.is_none() {
                own.push(c);
            }
        }
        own
    }

    /// Whatever encloses the control that stands there, the innermost first, each with all that is in it.
    pub(crate) fn enclosing(&self, at: usize) -> impl Iterator<Item = &[Control]> {
        let mut depth = self.controls[at].depth;
        (0..at).rev().filter_map(move |from| {
            // What isn't further out than the last one stands beside it.
            let outer = self.controls[from].depth;
            if outer >= depth {
                return None;
            }
            depth = outer;
            let inner = self.controls[from + 1..].iter().take_while(|c| c.depth > outer).count();
            Some(&self.controls[from..=from + inner])
        })
    }

    /// The controls of the window this one is in, itself included. A dialog that says nothing belongs to
    /// what is around it.
    pub fn around(&self, id: Id) -> &[Control] {
        let window = |all: &&[Control]| match all[0].role {
            Role::Window => true,
            Role::Dialog => !all[0].label.is_empty() || all[1..].iter().any(Control::speaks),
            _ => false,
        };
        let at = self.controls.iter().position(|c| c.id == id);
        at.and_then(|at| self.enclosing(at).find(window)).unwrap_or(&self.controls)
    }
}

#[cfg(test)]
#[path = "../tests/unit/view.rs"]
mod tests;
