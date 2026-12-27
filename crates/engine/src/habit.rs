//! What "don't ask again" is for: one thing in one app, together with everything filled in, chosen and selected
//! around it and with what its window says it is about. Whatever of that is another, asks again.

use crate::asking::clock;
use crate::draft::{SMALL, along};
use crate::hands::App;
use crate::view::{Control, Id, Role, View};

/// What to keep. Nothing if it can't be told whether it would be the same: where a longer text or a secret is
/// filled in, not all of the window could be read, or something else there has the same name: "Add" stands
/// beside each guest. `what` names the thing itself, `itself` is the control
/// whose state is in there already.
pub(crate) fn habit(
    app: &App,
    view: &View,
    around: &[Control],
    itself: Option<Id>,
    what: Vec<String>,
) -> Option<Vec<String>> {
    let long = |c: &Control| c.secure || c.role == Role::Area && !c.value.trim().is_empty();
    let this = around.iter().find(|c| Some(c.id) == itself);
    let twin = |c: &Control| {
        this.is_some_and(|t| c.id != t.id && (c.role, &c.label, c.of) == (t.role, &t.label, t.of))
    };
    if view.cut || around.iter().any(|c| long(c) || twin(c)) {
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
    let says = says.into_iter().map(str::to_owned);
    // Whose pages it is about: the same button is another one on another site.
    let mut sites: Vec<String> = Vec::new();
    sites.extend(this.and_then(|c| c.place.told()).map(|on| format!("itself {on}")));
    for site in around.iter().flat_map(|c| c.place.sites()) {
        let on = format!("on {site}");
        if !sites.contains(&on) {
            sites.push(on);
        }
    }
    Some([app.key.clone()].into_iter().chain(sites).chain(what).chain(set).chain(says).collect())
}
