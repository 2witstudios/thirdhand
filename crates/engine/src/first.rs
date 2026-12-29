//! What may go to a window in which the agent has used nothing yet: a few keys, and menu items that act neither on the cursor nor on what
//! is selected. Whether it is the window that the agent was shown, and untouched since, only the platform can tell.

use crate::chord::Chord;
use crate::deeds::CLOSES;
use crate::found::Found;
use crate::guard::Case;
use crate::hands::{Action, Kind};
use crate::known::{EDITS, FORMATS, LOOKING, MAKES, TOUCHES};
use crate::letters::{readable, spaced};
use crate::names::{drafts, undo};
use crate::reach::{Thing, reach};
use crate::risk::{Risk, called, told};
use crate::saving::saves;
use crate::table::Table;

/// Whether it may.
pub(crate) fn may(table: &Table, kind: Kind, action: &Action) -> bool {
    table.strange.get() && beside(table, kind, action)
}

/// Whether it is one of these, whatever the agent has used there. An item is unless its name says otherwise or can't be read.
pub(crate) fn beside(table: &Table, kind: Kind, action: &Action) -> bool {
    // There nearly everything is done to what is selected: F can forward a mail, and O opens it.
    let picky = matches!(kind, Kind::Messenger | Kind::Files);
    let one = |c: &Chord| match &*c.key {
        "s" => true,
        "p" | "n" => !c.shift,
        "f" => !c.shift && kind != Kind::Messenger,
        "o" => !c.shift && !picky,
        _ => false,
    };
    let closes = |p: &String| CLOSES.has(&spaced(&readable(p)));
    let refused =
        |p: &String| [&EDITS, &FORMATS, &TOUCHES].iter().any(|l| l.names(p)) || closes(p) || undo(p);
    match (pressed(table, action), action) {
        (Some(c), _) => one(c) && command(c),
        (None, Action::Menu(item)) => {
            let [first, .., last] = &item.path[..] else { return false };
            item.path.iter().all(|p| told(p) && !refused(p))
                && (!picky || LOOKING.names(first) || MAKES.names(last))
        }
        _ => false,
    }
}

/// The keys, whatever menu's item stands for them now.
fn pressed<'a>(table: &'a Table, action: &Action) -> Option<&'a Chord> {
    table.chord.as_ref().filter(|_| matches!(action, Action::Keys(..) | Action::Menu(_)))
}

fn command(c: &Chord) -> bool {
    c.cmd != c.ctrl && !c.alt
}

/// To save where the agent has used nothing yet keeps what the person did there, so that is for them to say.
pub(crate) fn theirs(table: &Table, case: &Case<'_>, found: Option<Found>) -> Option<Found> {
    let Case { app, action, view, .. } = case;
    // An item can have a name that nobody knows, but its key is the same everywhere.
    let key = pressed(table, action).is_some_and(|c| c.is("s") && command(c));
    let item = |t: &Thing| matches!(t, Thing::Item(p) if saves(p) || p.last().is_some_and(|l| drafts(l)));
    if !table.strange.get() || !key && !reach(app, action, view).iter().any(item) {
        return found;
    }
    let title =
        format!("{}, though this agent has used nothing there yet: it saves what you did", called(action));
    let risks = found.iter().flat_map(|f| f.risks.clone()).chain([Risk::Ruled]).collect();
    Some(Found { title, risks, habit: None, sale: false, ..found.unwrap_or_default() })
}
