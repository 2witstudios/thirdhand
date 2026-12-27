//! What goes along with a step: what is filled in, ticked, chosen and selected, whom and what else its window
//! names, the sums of money, and how much of it couldn't be told.

use std::collections::HashSet;

use crate::hands::{Action, App};
use crate::money::amounts;
use crate::names::{self, answers};
use crate::reach::{Thing, reach};
use crate::risk::{Found, Risk, blank, quoted};
use crate::says::sentence;
use crate::view::{Control, Id, Role, Tick, View};

/// How many controls a window has at most when it is about one thing.
pub(crate) const SMALL: usize = 40;
/// How many sums of money are told, of each sort.
const MANY: usize = 12;
/// How far from it something stands that is probably about it.
pub(crate) const NEAR: usize = 5;

/// What a person has to know of a step beside its name.
#[derive(Default)]
pub(crate) struct Draft {
    /// Sums of money: those of the step first, then the nearest.
    pub(crate) sums: Vec<String>,
    /// The same in lists, where a price can be one of many things for sale, or the total.
    pub(crate) listed: Vec<String>,
    /// What is filled in, ticked, chosen and selected.
    pub(crate) set: Vec<String>,
    /// What else stands there: a recipient, an attachment, a line of an order.
    pub(crate) there: Vec<String>,
    /// How many more there are that this doesn't tell.
    pub(crate) untold: usize,
    /// What couldn't be read: a password, or what this call filled in and the window no longer shows.
    pub(crate) unread: Vec<String>,
    /// Whether a picture beside it couldn't be read.
    pub(crate) picture: bool,
}

impl Draft {
    pub(crate) fn of(app: &App, action: &Action, view: &View, around: &[Control], found: &Found) -> Draft {
        // What is selected behind a dialog is what the dialog is about.
        let behind =
            view.controls.iter().filter(|c| c.selected && c.role == Role::Row && !around.contains(c));
        // What keys come to is named by what they press, and the control they land on goes along.
        let subject = action.control().filter(|_| !matches!(action, Action::Keys(..))).map(|c| c.id);
        let along_it = around.iter().chain(behind).filter(|c| Some(c.id) != subject);
        let along_it: Vec<(&Control, String)> = along_it.filter_map(|c| Some((c, along(c)?))).collect();
        let secrets = around.iter().filter(|c| c.secure).map(|c| quoted(&c.label));
        let mut draft = Draft { unread: secrets.collect(), ..Draft::default() };
        let mut sums = Sums::default();
        // What it is done to and what goes along has its sums told, also where the rest of it is shortened.
        let things = reach(app, action, view);
        let on: Vec<&Control> = things.iter().flat_map(Thing::controls).chain(action.control()).collect();
        sums.add(&found.title);
        let itself = on.iter().copied().filter(|c| !matches!(action, Action::Keys(..)) || !c.role.writes());
        for c in itself.chain(along_it.iter().map(|(c, _)| *c)).filter(|c| !c.secure) {
            [&c.label, &c.value].into_iter().for_each(|t| sums.add(t));
        }
        let set: Vec<String> = along_it.into_iter().map(|(_, told)| told).collect();
        // A step that only goes somewhere or opens a file isn't about the window.
        if matches!(found.risks[..], [Risk::Go | Risk::Open] | [Risk::Open, Risk::Install]) {
            return Draft { sums: sums.told(), set, ..draft };
        }
        let at = action.control().and_then(|on| around.iter().position(|c| c.id == on.id));
        let at = at.unwrap_or(around.len());
        let mut nearest: Vec<(usize, &Control)> = around.iter().enumerate().collect();
        nearest.sort_by_key(|(i, _)| i.abs_diff(at));
        let texts = |c: &&Control| !c.role.writes() && Some(c.id) != subject && !c.secure;
        let mut listed = Sums::default();
        for (_, c) in nearest.iter().filter(|(_, c)| texts(c)) {
            let into = if c.role == Role::Row { &mut listed } else { &mut sums };
            [&c.label, &c.value].into_iter().for_each(|t| into.add(t));
        }
        let known: HashSet<&str> = found.says.iter().map(String::as_str).chain([app.name.as_str()]).collect();
        let small = around.len() <= SMALL;
        let mut once = HashSet::new();
        for (i, c) in around.iter().enumerate().filter(|(_, c)| texts(c) && c.of.is_none()) {
            let near = |text: &str| i.abs_diff(at) <= NEAR && !sentence(text);
            for text in names(c) {
                if known.contains(text) || found.title.contains(&quoted(text)) || !once.insert(text) {
                    continue;
                }
                // A sentence that belongs to it is among what the window says.
                if small || near(text) || carries(text) {
                    draft.there.push(quoted(text));
                } else {
                    draft.untold += 1;
                }
            }
        }
        draft.there.sort_by_key(|text| !carries(text));
        let places = around.iter().enumerate().filter(|(_, c)| on.iter().any(|o| o.id == c.id));
        draft.picture = places.into_iter().any(|(i, _)| picture_near(around, i, NEAR));
        Draft { sums: sums.told(), listed: listed.told(), set, ..draft }
    }
}

/// Sums of money, each once.
#[derive(Default)]
struct Sums(Vec<String>);

impl Sums {
    fn add(&mut self, text: &str) {
        if self.0.len() > MANY {
            return;
        }
        for sum in amounts(text) {
            // One more than are told says that there are more.
            if self.0.len() <= MANY && !self.0.contains(&sum) {
                self.0.push(sum);
            }
        }
    }

    fn told(mut self) -> Vec<String> {
        if self.0.len() > MANY {
            self.0.truncate(MANY);
            self.0.push("and more sums".to_owned());
        }
        self.0
    }
}

/// What stands on a control that says who or what is there. Nothing if [`along`] tells it, or if every window
/// has it.
pub(crate) fn names(c: &Control) -> Vec<&str> {
    let all = match c.role {
        // The question has the window's title already.
        Role::Window | Role::Dialog | Role::Tab | Role::Disclosure => return Vec::new(),
        Role::Button | Role::Link if !other(c) => return Vec::new(),
        role if role.acts() && !matches!(role, Role::Button | Role::Link | Role::Image | Role::Row) => {
            return Vec::new();
        }
        _ if along(c).is_some() => return Vec::new(),
        _ => [c.label.as_str(), c.value.as_str()],
    };
    all.into_iter().filter(|t| !blank(t)).collect()
}

/// Whether it is a button or the like whose name isn't one that buttons have everywhere.
pub(crate) fn other(c: &Control) -> bool {
    matches!(c.role, Role::Button | Role::Link)
        && !blank(&c.label)
        && !names::known(&c.label)
        && answers(&c.label).is_none()
        && !names::agrees(&c.label)
}

/// Whether a name is one of somebody or something that goes along: an address or a file.
pub(crate) fn carries(label: &str) -> bool {
    label.contains('@') || names::file(label)
}

/// Whether a picture without a name stands no further from it than this.
pub(crate) fn picture_near(around: &[Control], at: usize, far: usize) -> bool {
    let near = &around[at.saturating_sub(far)..around.len().min(at + far + 1)];
    let unread = |c: &Control| c.role == Role::Image && blank(&c.label) && blank(&c.value);
    let itself: Option<Id> = around.get(at).map(|c| c.id);
    near.iter().any(|c| Some(c.id) != itself && unread(c))
}

/// What a control says that goes along with a step: what is chosen, filled in or ticked.
pub(crate) fn along(c: &Control) -> Option<String> {
    let name = quoted(if c.label.trim().is_empty() { &c.value } else { &c.label });
    if c.secure {
        None
    } else if c.selected && c.of.is_none() {
        Some(format!("{name} selected"))
    } else if c.tick == Some(Tick::On) {
        Some(format!("{name} on"))
    } else if c.tick == Some(Tick::Mixed) {
        Some(format!("{name} partly on"))
    } else if c.tick.is_some() && c.role != Role::Radio {
        Some(format!("{name} off"))
    } else {
        let set = c.role.writes() || c.role.counts() || c.role.unfolds() && c.value != c.label;
        (set && !c.value.trim().is_empty()).then(|| format!("{}: {}", quoted(&c.label), quoted(&c.value)))
    }
}
