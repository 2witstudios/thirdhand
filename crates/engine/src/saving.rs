//! What saves the open document: the button, the menu's item and the key are one thing, and it is only that where the
//! window says of nothing else.

use crate::choosing::at_once;
use crate::draft::SMALL;
use crate::hands::{App, Kind};
use crate::money::amounts;
use crate::names;
use crate::reach::{Cursor, cursor};
use crate::says::{risks, scope, sentence, statement};
use crate::view::{Control, Role, View};

/// The window that a menu's item or a key is for.
pub(crate) fn at_cursor<'v>(app: &App, view: &'v View) -> &'v [Control] {
    let on = if let Cursor::In(c) = cursor(view) { Some(c) } else { None };
    scope(app, view, on.as_ref())
}

/// Whether a menu's item saves what is open.
pub(crate) fn saves(path: &[String]) -> bool {
    path.last().is_some_and(|last| names::saves(last) || path.len() == 2 && names::saves_in(&path[0], last))
}

/// The button of the window that does what this item of a menu does, if it saves: the one that only keeps a draft where
/// there is no other.
pub(crate) fn save_button<'v>(app: &App, path: &[String], view: &'v View) -> Option<&'v Control> {
    let all = || at_cursor(app, view).iter().filter(|c| c.role == Role::Button && names::saves(&c.label));
    all().find(|c| !names::drafts(&c.label)).or_else(|| all().next()).filter(|_| saves(path))
}

/// Whether something is filled in, chosen or selected in it, or could have been.
pub(crate) fn sets(c: &Control) -> bool {
    let holds = c.role.writes() || c.role.counts() || c.role == Role::Popup;
    let chosen = c.selected && !matches!(c.role, Role::Tab | Role::Option);
    c.of.is_none() && (c.tick.is_some() || c.secure || chosen || holds && !c.value.trim().is_empty())
}

/// Why saving here is more than keeping the open document. Whatever was chosen or filled in ran because the
/// button that commits it would be judged; and the window can say what else comes of it. A draft commits nobody to
/// anything.
pub(crate) fn saves_more(app: &App, around: &[Control], by: Option<&Control>) -> bool {
    let page = app.kind == Kind::Browser || around.iter().any(Control::in_page);
    // Without a button that commits it, a choice counted at once and was asked then.
    let button = |c: &Control| c.role == Role::Button && (names::commits(&c.label) || names::saves(&c.label));
    let draft = by.is_some_and(|c| names::drafts(&c.label));
    let pending = !draft && around.iter().any(button);
    let itself = |c: &Control| by.is_some_and(|b| b.id == c.id && !b.role.writes());
    let beside = |c: &Control| sets(c) && c.role != Role::Area && !itself(c);
    let tells = |c: &&Control| c.role != Role::Row && !c.role.writes();
    let mut texts = around.iter().filter(tells).flat_map(|c| [c.label.as_str(), &c.value]);
    // In a large window a sentence can be about anything.
    let small = around.len() <= SMALL;
    let warns = |t: &str| !amounts(t).is_empty() || sentence(t) && !risks(t).is_empty();
    let more = |t: &str| warns(t) || sentence(t) && (small && !statement(t) || at_once(&[t]));
    page || pending && around.iter().any(beside) || texts.any(more)
}
