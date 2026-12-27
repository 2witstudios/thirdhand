//! What a browser has of its own around a page: its buttons, its field for addresses and its dialogs.

use crate::hands::{App, Kind};
use crate::known::*;
use crate::letters::{readable, spaced};
use crate::names::{self, answers, known, one};
use crate::phrases::*;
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
    ADDRESSES.has(&spaced(&readable(field))) || known(field)
}

/// Whether it speaks of handing over a file.
pub(crate) fn uploads(label: &str) -> bool {
    let words = spaced(&readable(label));
    UPLOADS.has(&words) || UPLOADS_UNSPACED.holds(&words)
}

/// Whether a field takes the name of a file.
pub(crate) fn file_name(field: &str) -> bool {
    FILE_NAMES.is(&spaced(&readable(field)))
}

/// Whether a button prints.
pub(crate) fn prints(label: &str) -> bool {
    PRINTS.is(&spaced(&readable(label)))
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
    if buttons().any(|b| names::saves(&b.label) || prints(&b.label)) {
        return false;
    }
    let holds = |o: &Control| match o.role {
        Role::Dialog => uploads(&o.label),
        Role::Field | Role::Combo => file_name(&o.label),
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
        matches!(o.role, Role::Text | Role::Checkbox) || o.role.writes() && !names::searches(&o.label)
    });
    choice && buttons().any(|b| takes(&b.label) || other(&b.label))
        || buttons().any(|b| takes(&b.label)) && (named || !else_)
}
