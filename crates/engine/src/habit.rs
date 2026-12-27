//! What a yes to one button is kept for. "Always": together with everything filled in, chosen and selected around it
//! and with what its window says it is about. Whatever of that is another, asks again. "For this job": whatever is
//! filled in, in a window of the same name.

use std::collections::BTreeSet;

use crate::asking::clock;
use crate::draft::{NEAR, SMALL, along, carries, names};
use crate::hands::App;
use crate::money::amounts;
use crate::says::sentence;
use crate::view::{Control, Id, Role, View};

/// What a rule for one button can be for.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Habit {
    /// With all that is around it. Nothing where that would be too much to go by: a longer text, or a secret.
    pub(crate) exactly: Option<Vec<String>>,
    /// Whatever is filled in.
    pub(crate) anyhow: Vec<String>,
}

impl Habit {
    /// The same in a list of this name.
    pub(crate) fn listed(mut self, name: &str) -> Habit {
        self.exactly.iter_mut().chain([&mut self.anyhow]).for_each(|h| h.insert(1, name.to_owned()));
        self
    }
}

/// What to keep. Nothing if it can't be told whether it would be the same: not all of the
/// window could be read, or something else there has the same name: "Add" stands
/// beside each guest. `what` names the thing itself, `itself` is the control
/// whose state is in there already.
pub(crate) fn habit(
    app: &App,
    view: &View,
    around: &[Control],
    itself: Option<Id>,
    what: Vec<String>,
) -> Option<Habit> {
    let long = |c: &Control| c.secure || c.role == Role::Area && !c.value.trim().is_empty();
    let this = around.iter().find(|c| Some(c.id) == itself);
    let twin = |c: &Control| {
        this.is_some_and(|t| c.id != t.id && (c.role, &c.label, c.of) == (t.role, &t.label, t.of))
    };
    if view.cut || around.iter().any(twin) {
        return None;
    }
    let selected = view.controls.iter().filter(|c| c.selected && c.role == Role::Row);
    let set = around.iter().filter(|c| c.role != Role::Row).chain(selected);
    let set = set.filter(|c| c.of.is_none() && Some(c.id) != itself).filter_map(along);
    // A large window says too much that has nothing to do with it. What it is about stands in its title.
    let all = around.len() <= SMALL || around.first().is_some_and(|w| w.role == Role::Dialog);
    let about = |c: &&Control| match c.role {
        Role::Window | Role::Dialog | Role::Heading => true,
        Role::Text | Role::Page | Role::Group => all,
        _ => false,
    };
    let mut says: Vec<&str> = Vec::new();
    for text in around.iter().filter(about).flat_map(|c| [c.label.as_str(), &c.value]) {
        if !text.trim().is_empty() && clock(text).is_none() && !says.contains(&text) {
            says.push(text);
        }
    }
    // Whom it goes to can stand on a button, in a list or under a picture, and what it costs as well. Whatever the
    // question tells of that belongs to it.
    let at = around.iter().position(|c| Some(c.id) == itself).unwrap_or(around.len());
    let there = around.iter().enumerate().filter(|(i, c)| *i != at && c.of.is_none() && !c.role.writes());
    let there = there.flat_map(|(i, c)| names(c).into_iter().map(move |text| (i.abs_diff(at) <= NEAR, text)));
    for (near, text) in there {
        let told = all || near && !sentence(text) || carries(text);
        if told && clock(text).is_none() && !says.contains(&text) {
            says.push(text);
        }
    }
    let texts = around.iter().filter(|c| !c.role.writes()).flat_map(|c| [&c.label, &c.value]);
    let sums: BTreeSet<String> = texts.flat_map(|t| amounts(t)).collect();
    let says = says.into_iter().map(str::to_owned).chain(sums);
    // Whose pages it is about: the same button is another one on another site.
    let mut sites: Vec<String> = Vec::new();
    sites.extend(this.and_then(|c| c.place.told()).map(|on| format!("itself {on}")));
    for site in around.iter().flat_map(|c| c.place.sites()) {
        let on = format!("on {site}");
        if !sites.contains(&on) {
            sites.push(on);
        }
    }
    let window = around.first().filter(|w| matches!(w.role, Role::Window | Role::Dialog));
    let window = window.map(|w| format!("in {}", w.label));
    let whatever = [app.key.clone(), "whatever is filled in".to_owned()];
    let anyhow = whatever.into_iter().chain(window).chain(what.iter().cloned()).collect();
    let exactly = [app.key.clone()].into_iter().chain(sites).chain(what).chain(set).chain(says).collect();
    let exactly = Some(exactly).filter(|_| !around.iter().any(long));
    Some(Habit { exactly, anyhow })
}
