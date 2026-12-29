//! An app that isn't real: what it shows, what it knows, and what its controls do.
//!
//! The two are kept apart on purpose. `control` is what a window shows; `knows` is what the app was
//! told. Real apps let them drift, and a receipt has to be true of the second.

use super::files::Opens;
use super::keys::OPTIONS;
use std::time::Duration;

use crate::{App, Chord, Control, File, Holds, Id, Kind, Moment, Place, Role, Site, Tick, What};

/// What the app itself holds to be true of a control.
#[derive(Clone, PartialEq, Debug, Default)]
#[allow(missing_docs)]
pub struct Known {
    pub value: String,
    pub tick: Option<Tick>,
    pub selected: bool,
}

/// A control and what is behind it.
#[derive(Clone, Debug, Default)]
pub struct Widget {
    /// What the window shows.
    pub control: Control,
    /// What the app knows.
    pub knows: Known,
    /// What happens when it is used.
    pub does: Vec<Does>,
    /// The page it is on; every page when there is none.
    pub page: Option<u8>,
    /// Whether it is out of sight for now.
    pub hidden: bool,
    /// What a pop-up offers.
    pub options: Vec<String>,
    /// Whether its options are showing.
    pub open: bool,
    /// It shows what it is given and doesn't tell its app.
    pub echoes: bool,
    /// The most characters it takes.
    pub most: Option<usize>,
    /// It works only in front.
    pub shy: bool,
    /// Its list takes the person's keyboard while it opens, also from behind.
    pub grabs: bool,
    /// And has it until it is closed.
    pub keeps: bool,
    /// A box that goes from on to mixed, and from there to off.
    pub three: bool,
    /// Its list can't be closed: that loads its options once more.
    pub reloads: bool,
    /// They are loading.
    pub empty: bool,
}

/// Something an app does by itself or when told.
#[derive(Clone, PartialEq, Debug)]
#[allow(missing_docs)]
pub enum Does {
    /// Changes what a control says. `{3}` stands for what the app knows of control 3.
    Say(u64, String),
    Show(u64, bool),
    Page(u8),
    Clear(u64),
    /// Ticks a box, or takes the tick out.
    Flip(u64),
    /// Shows a list's options, as when the person opens it.
    Unfold(u64),
    Enable(u64, bool),
    Rename(u64, String),
    /// Writes a line in the app's own record.
    Record(String),
    Save(String),
    /// The first if the app knows this of the control, or else the second.
    If(u64, String, Vec<Does>, Vec<Does>),
    /// The same, this many milliseconds later.
    Later(u64, Box<Does>),
    /// The platform hears this, as when a click of the person's was lost.
    Heard(What),
    /// Asks for the front, as some apps do.
    ComeForward,
    /// Answers nothing and does nothing for this many milliseconds.
    Nap(u64),
    /// Its page says that it is loading for this many milliseconds.
    Load(u64),
    /// Takes the page that a control is on to another address, and changes nothing else about it.
    Lead(u64, String),
    /// Something of this sort is put on the clipboard, by the app or by the person.
    Copy(Holds),
    Quit,
}

/// An item of its menu bar.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct Item {
    pub path: Vec<String>,
    pub keys: Option<Chord>,
    pub does: Vec<Does>,
    /// Disabled while the app is behind another.
    pub shy: bool,
}

/// How an app answers what is done to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Manner {
    /// It says at once that it handled it.
    Handled,
    /// It says so in an event.
    Promised,
    /// It says nothing.
    Quiet,
}

/// An app that isn't real.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct FakeApp {
    pub app: App,
    pub widgets: Vec<Widget>,
    pub items: Vec<Item>,
    pub page: u8,
    pub focus: Option<Id>,
    /// Says where its cursor is only when it has been in front for so many milliseconds.
    pub mum: Option<u64>,
    /// The button that Return presses.
    pub default: Option<Id>,
    pub files: Vec<File>,
    /// Its window for opening files.
    pub opens: Option<Opens>,
    /// What the platform doesn't have used, by its number, and why.
    pub withheld: Vec<(u64, &'static str)>,
    /// Whether it has more than is ever read.
    pub cut: bool,
    /// Until when its page says that it is still loading.
    pub loads: Moment,
    /// Its windows that should hold a page and have none.
    pub pageless: Vec<(Id, Option<&'static str>)>,
    pub manner: Manner,
    /// Milliseconds it takes to do anything.
    pub lag: u64,
    /// Until when it answers nothing.
    pub hangs: Moment,
    /// What it wrote down of what it was told.
    pub record: Vec<String>,
}

/// A control, to be described further.
pub fn w(role: Role, label: &str) -> Widget {
    let tick = matches!(role, Role::Checkbox | Role::Switch | Role::Radio).then_some(Tick::Off);
    let (label, value) = if role == Role::Text { ("", label) } else { (label, "") };
    let depth = u8::from(!matches!(role, Role::Window | Role::Dialog));
    let control =
        Control { role, label: label.into(), value: value.into(), tick, depth, ..Control::default() };
    Widget { knows: Known { tick, ..Known::default() }, control, ..Widget::default() }
}

impl Widget {
    /// What it holds, and its app knows.
    pub fn holds(mut self, value: &str) -> Widget {
        self.control.value = value.to_owned();
        self.knows.value = value.to_owned();
        self
    }

    /// The options it offers. It shows the first.
    pub fn offers(mut self, options: &[&str]) -> Widget {
        self.options = options.iter().map(|&o| o.to_owned()).collect();
        self.holds(options.first().unwrap_or(&""))
    }

    /// What using it does.
    pub fn does(mut self, does: Vec<Does>) -> Widget {
        self.does = does;
        self
    }

    /// The page it is on.
    pub fn on(mut self, page: u8) -> Widget {
        self.page = Some(page);
        self
    }

    /// Out of sight until shown.
    pub fn hidden(mut self) -> Widget {
        self.hidden = true;
        self
    }

    /// A password field.
    pub fn secret(mut self) -> Widget {
        self.control.secure = true;
        self
    }

    /// Part of a web page.
    pub fn in_page(self) -> Widget {
        self.at("https://example.com/")
    }

    /// Part of the page with this address.
    pub fn at(mut self, address: &str) -> Widget {
        self.control.place = Place::page(address, None);
        self
    }

    /// A link to this address.
    pub fn leads(mut self, address: &str) -> Widget {
        self.control.leads = Site::linked(address, "");
        self
    }

    /// Part of a frame with this address, in the page with that one.
    pub fn framed(mut self, address: &str, around: &str) -> Widget {
        self.control.place = Place::page(address, Some(&Place::page(around, None)));
        self
    }

    fn follow(&mut self) {
        self.control.tick = self.knows.tick;
        self.control.selected = self.knows.selected;
        self.control.value.clone_from(&self.knows.value);
    }
}

impl FakeApp {
    /// An app with these controls, numbered from 1 in this order.
    pub fn new(run: u64, name: &str, mut widgets: Vec<Widget>) -> FakeApp {
        for (id, widget) in (1..).zip(&mut widgets) {
            widget.control.id = Id(run * 1000 + id);
        }
        let (name, key) = (name.to_owned(), format!("test.{}", name.to_lowercase()));
        let app = App { run, name, key, kind: Kind::Ordinary, running: true, installed: true };
        FakeApp {
            app,
            widgets,
            items: Vec::new(),
            page: 0,
            focus: None,
            mum: None,
            default: None,
            files: Vec::new(),
            opens: None,
            withheld: Vec::new(),
            cut: false,
            loads: Moment::default(),
            pageless: Vec::new(),
            manner: Manner::Promised,
            lag: 20,
            hangs: Moment::default(),
            record: Vec::new(),
        }
    }

    /// Adds a menu item: `"File > Save"`, its keys, what it does, whether only in front.
    pub fn item(mut self, path: &str, keys: &str, does: Vec<Does>, shy: bool) -> FakeApp {
        let path = path.split(" > ").map(str::to_owned).collect();
        self.items.push(Item { path, keys: Chord::parse(keys).ok(), does, shy });
        self
    }

    /// The number of its nth control.
    pub fn id(&self, n: u64) -> Id {
        Id(self.app.run * 1000 + n)
    }

    /// Its nth control.
    pub fn nth(&mut self, n: u64) -> Option<&mut Widget> {
        let id = self.id(n);
        self.find(id)
    }

    pub(crate) fn find(&mut self, id: Id) -> Option<&mut Widget> {
        self.widgets.iter_mut().find(|w| w.control.id == id)
    }

    fn visible(&self, w: &Widget) -> bool {
        let c = &w.control;
        // An empty text isn't told: one without anything is one that couldn't be read.
        let empty = matches!(c.role, Role::Text | Role::Heading) && c.label.is_empty() && c.value.is_empty();
        !w.hidden && !empty && w.page.is_none_or(|p| p == self.page)
    }

    /// What its windows show.
    pub fn controls(&self) -> Vec<Control> {
        let mut all = Vec::new();
        for w in self.widgets.iter().filter(|w| self.visible(w)) {
            all.push(w.control.clone());
            if w.open && w.empty {
                let id = Id(OPTIONS + w.control.id.0 * 100 + 99);
                all.push(Control { id, ..self::w(Role::Text, "Loading…").control });
            } else if w.open {
                all.extend(w.options.iter().enumerate().map(|(i, o)| Control {
                    id: Id(OPTIONS + w.control.id.0 * 100 + i as u64),
                    role: Role::Option,
                    label: o.clone(),
                    of: Some(w.control.id),
                    place: w.control.place.clone(),
                    depth: w.control.depth + 1,
                    ..Control::default()
                }));
            }
        }
        all
    }

    /// Fills in `{3}` with what the app knows of control 3.
    pub(crate) fn told(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (n, w) in (1..).zip(&self.widgets) {
            let mark = format!("{{{n}}}");
            if out.contains(&mark) {
                let known = match w.knows.tick {
                    Some(Tick::On) => "on",
                    Some(_) => "off",
                    None => &w.knows.value,
                };
                out = out.replace(&mark, known);
            }
        }
        out
    }

    /// Does one thing that needs no clock. Gives back what does.
    pub(crate) fn effect(&mut self, does: &Does, now: Moment) -> Vec<Does> {
        match does {
            Does::Say(n, text) => {
                let text = self.told(text);
                if let Some(w) = self.nth(*n) {
                    w.knows.value = text;
                    w.follow();
                }
            }
            Does::Show(n, on) => drop(self.nth(*n).map(|w| w.hidden = !on)),
            Does::Page(p) => self.page = *p,
            Does::Flip(n) => self.flip(self.id(*n)),
            Does::Clear(n) => {
                if let Some(w) = self.nth(*n) {
                    w.knows.value.clear();
                    w.follow();
                }
            }
            Does::Enable(n, on) => drop(self.nth(*n).map(|w| w.control.disabled = !on)),
            Does::Rename(n, label) => drop(self.nth(*n).map(|w| w.control.label.clone_from(label))),
            Does::Record(text) => self.record.push(self.told(text)),
            Does::Save(path) => {
                self.files.retain(|f| f.path != *path);
                self.files.push(File { path: path.clone(), written: now });
            }
            Does::If(n, value, yes, no) => {
                let holds = self.nth(*n).is_some_and(|w| w.knows.value == *value);
                return if holds { yes.clone() } else { no.clone() };
            }
            Does::Unfold(n) => {
                if let Some(list) = self.nth(*n) {
                    (list.open, list.empty) = (true, false);
                }
            }
            Does::Nap(ms) => self.hangs = now + Duration::from_millis(*ms),
            Does::Load(ms) => self.loads = now + Duration::from_millis(*ms),
            Does::Lead(n, address) => self.lead(self.id(*n), address),
            Does::Quit => self.app.running = false,
            Does::Later(..) | Does::ComeForward | Does::Heard(_) | Does::Copy(_) => {
                return vec![does.clone()];
            }
        }
        Vec::new()
    }

    /// Takes in a new value, as an app that was told of it does.
    pub(crate) fn hear(&mut self, id: Id, value: &str) {
        if let Some(w) = self.find(id) {
            w.knows.value = value.chars().take(w.most.unwrap_or(usize::MAX)).collect();
            w.follow();
        }
    }

    /// Uses a control that has a state, as a click does.
    pub(crate) fn flip(&mut self, id: Id) {
        let Some(w) = self.find(id) else { return };
        let role = w.control.role;
        match role {
            Role::Checkbox | Role::Switch => {
                w.knows.tick = Some(w.flipped());
                w.follow();
            }
            Role::Radio | Role::Tab | Role::Row | Role::Option => {
                for w in self.widgets.iter_mut().filter(|w| w.control.role == role) {
                    let this = w.control.id == id;
                    w.knows.selected = this && role != Role::Radio;
                    if role == Role::Radio {
                        w.knows.tick = Some(if this { Tick::On } else { Tick::Off });
                    }
                    w.follow();
                }
            }
            _ => {}
        }
    }
}
