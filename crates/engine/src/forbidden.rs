//! What isn't done whatever the rules say: typing passwords, and opening what isn't installed.

use crate::deed::No;
use crate::done_on;
use crate::hands::{Action, App};
use crate::names;
use crate::own::asks_with;
use crate::reach::{Cursor, Thing, blind, cursor, reach};
use crate::view::{Control, View};

/// Nothing is typed into a password field, nor where it can't be told whether it is one.
const PASSWORDS: &str = "always/passwords";

/// What no rule allows.
pub(crate) fn forbidden(app: &App, action: &Action, view: &View, puts: bool) -> Option<No> {
    // What a page asks for in the browser's own field stands beside it, and the field can be without a name.
    let asks = |c: &Control| {
        let around = asks_with(app, c, view).unwrap_or_default();
        around.iter().any(|o| [&o.label, &o.value].iter().any(|t| names::password(t)))
    };
    let secret = |c: &Control| c.secure || c.role.writes() && (names::password(&c.label) || asks(c));
    if matches!(action, Action::Start(_)) && !(app.running || app.installed) {
        let why = "It isn't where apps are installed, so it won't be opened.";
        return Some(No::new(why, "always/installed"));
    }
    // A menu can type as well as any keys do, whatever its item is called.
    if let (Action::Menu(_), Cursor::In(c)) = (action, cursor(view))
        && secret(&c)
    {
        let why =
            "The cursor is in a password field, where thirdhand does nothing. Click somewhere else first.";
        return Some(No::new(why, PASSWORDS));
    }
    // A key that a menu item stands for goes as that item, whose name says nothing of it.
    if puts && blind(&cursor(view)) {
        return Some(No::new(done_on::UNTOLD, PASSWORDS));
    }
    let returns = matches!(action, Action::Keys(chord, _) if !chord.puts());
    let why = reach(app, action, view).iter().find_map(|thing| match thing {
        Thing::Written(Cursor::In(c)) | Thing::Set(c, _) | Thing::Picked { of: c, .. } if secret(c) => {
            Some("thirdhand doesn't type passwords. Ask the person to.")
        }
        Thing::Removed(all) if all.iter().any(secret) => {
            Some("thirdhand takes nothing out of a password field. Ask the person to.")
        }
        // By Return or a double click, on a button that pastes.
        Thing::Written(at) if blind(at) || returns && *at == Cursor::Nowhere => Some(done_on::UNTOLD),
        _ => None,
    });
    why.map(|why| No::new(why, PASSWORDS))
}
