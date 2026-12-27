//! What a browser has of its own around a page: its buttons, its field for addresses and its dialogs.

use crate::hands::{App, Kind};
use crate::known::*;
use crate::letters::{readable, spaced};
use crate::names::{self, known, one};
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

/// Whether a button of this name takes the file that was chosen.
pub(crate) fn picks_file(label: &str) -> bool {
    let words = spaced(&readable(label));
    OPENS.is(&words) || PICKS.is(&words) || uploads(label)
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
/// one by its button, by a field for a file's name, or by whatever stands there for files. One that saves or prints is
/// not.
pub(crate) fn hands_over(app: &App, c: &Control, view: &View) -> bool {
    let Some(dialog) = view.dialog(c.id).filter(|_| app.kind == Kind::Browser && !c.in_page()) else {
        return false;
    };
    let button = |is: &dyn Fn(&str) -> bool| dialog.iter().any(|b| b.role == Role::Button && is(&b.label));
    let holds = |o: &Control| match o.role {
        Role::Row => true,
        Role::Dialog => uploads(&o.label),
        Role::Field | Role::Combo => file_name(&o.label),
        _ => names::file(&o.label),
    };
    button(&picks_file) || dialog.iter().any(holds) && !button(&|l| names::saves(l) || prints(l))
}
