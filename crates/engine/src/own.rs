//! What a browser has of its own around a page: its buttons, its field for addresses and its dialogs.

use crate::hands::{App, Kind};
use crate::known::*;
use crate::letters::{readable, spaced};
use crate::names::{self, Answers, answers, known, one};
use crate::phrases::*;
use crate::says::asks;
use crate::view::{Control, Role, View};

/// Whether every browser and every dialog has a button of this name, so that it says nothing of a page.
pub(crate) fn everyday(label: &str) -> bool {
    let words = spaced(&readable(label));
    let lists =
        [&AGREES, &NOTED, &REFUSES, &COMMITS, &APPLIES, &SAVES, &OPENS, &PICKS, &PRINTS, &LEAVES, &BROWSERS];
    known(label) || one(&readable(label)) && lists.iter().any(|l| l.is(&words))
}

/// Whether a field is the one for an address.
pub(crate) fn address(field: &str) -> bool {
    ADDRESSES.has(&spaced(&readable(field)))
}

/// What a browser's own field stands in if a page asks something with it: the words, the field, OK and Cancel. What the
/// field is called says nothing, since it can be the page's own text, or no name at all.
pub(crate) fn asks_with<'v>(app: &App, c: &Control, view: &'v View) -> Option<&'v [Control]> {
    let own = app.kind == Kind::Browser && c.role.writes() && !c.in_page();
    let at = view.controls.iter().position(|o| o.id == c.id).filter(|_| own)?;
    let has = |all: &[Control], what| {
        let button = |b: &Control| b.role == Role::Button && !b.in_page() && answers(&b.label) == Some(what);
        all.iter().any(button)
    };
    let small = |all: &[Control]| all[0].role != Role::Window || asks(all);
    let mut around = view.enclosing(at).filter(|all| small(all));
    around.find(|all| has(all, Answers::Agrees) && has(all, Answers::Refuses))
}

/// Whether a browser's own field is one that a page asks something with.
pub(crate) fn asked(app: &App, c: &Control, view: &View) -> bool {
    asks_with(app, c, view).is_some()
}

/// Whether it speaks of handing over a file.
pub(crate) fn uploads(label: &str) -> bool {
    let words = spaced(&readable(label));
    UPLOADS.has(&words) || UPLOADS_UNSPACED.holds(&words)
}

/// Whether it is in a browser's own dialog for opening a file, which is chosen there for the website that asked. It is
/// one if something in it is a file, takes the name of one or speaks of handing one over; if there is a list or there are
/// pictures to open or choose from; or if it is called by its button, "Open", and says nothing else. A button alone
/// doesn't make it one: browsers have "Add" for bookmarks and "Open" for other apps.
pub(crate) fn hands_over(app: &App, c: &Control, view: &View) -> bool {
    let Some(dialog) = view.dialog(c.id).filter(|_| app.kind == Kind::Browser && !c.in_page()) else {
        return false;
    };
    let buttons = || dialog.iter().filter(|b| b.role == Role::Button);
    let words = |l: &str| spaced(&readable(l));
    if buttons().any(|b| uploads(&b.label)) {
        return true;
    }
    if buttons().any(|b| SAVES.names(&b.label) || PRINTS.names(&b.label)) {
        return false;
    }
    let holds = |o: &Control| match o.role {
        Role::Dialog => uploads(&o.label),
        Role::Field | Role::Combo => FILE_NAMES.names(&o.label) || FILES.names(&o.label),
        Role::Text | Role::Heading => false,
        _ => names::file(&o.label),
    };
    if dialog.iter().any(holds) {
        return true;
    }
    let takes = |l: &str| OPENS.is(&words(l)) || PICKS.is(&words(l));
    // One that isn't known may open it, in a language that isn't either.
    let other = |l: &str| !takes(l) && answers(l).is_none() && !known(l) && names::risks(l).is_empty();
    let choice = dialog.iter().any(|o| matches!(o.role, Role::Row | Role::Image));
    let named = dialog.first().is_some_and(|d| takes(&d.label));
    let else_ = dialog.iter().any(|o| {
        matches!(o.role, Role::Text | Role::Checkbox) || o.role.writes() && !SEARCHES.names(&o.label)
    });
    choice && buttons().any(|b| takes(&b.label) || other(&b.label))
        || buttons().any(|b| takes(&b.label)) && (named || !else_)
}
