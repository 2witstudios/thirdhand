//! What may go to a window in which the agent has used nothing yet: a few keys, and menu items that act neither on the cursor nor on what
//! is selected. Whether it is the window that the agent was shown, and untouched since, only the platform can tell.

use crate::chord::Chord;
use crate::deeds::CLOSES;
use crate::found::Found;
use crate::hands::{Action, App, Kind};
use crate::known::{EDITS, FORMATS, LOOKING, MAKES, TOUCHES};
use crate::letters::{readable, spaced};
use crate::names::undo;
use crate::reach::{Thing, reach};
use crate::risk::{Risk, called, told};
use crate::saving::saves;
use crate::view::View;

/// Whether it may. `keys`: those that it was given as, if a menu's item stands for them now.
pub(crate) fn may(kind: Kind, keys: Option<&Chord>, action: &Action) -> bool {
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
    match (keys, action) {
        (Some(c), _) | (None, Action::Keys(c, _)) => one(c) && c.cmd != c.ctrl && !c.alt,
        (None, Action::Menu(item)) => {
            let [first, .., last] = &item.path[..] else { return false };
            item.path.iter().all(|p| told(p) && !refused(p))
                && (!picky || LOOKING.names(first) || MAKES.names(last))
        }
        _ => false,
    }
}

/// To save where the agent has used nothing yet keeps what the person did there, so that is for them to say.
pub(crate) fn theirs(app: &App, action: &Action, view: &View, found: Option<Found>) -> Option<Found> {
    if !reach(app, action, view).iter().any(|thing| matches!(thing, Thing::Item(path) if saves(path))) {
        return found;
    }
    let title =
        format!("{}, though this agent has used nothing there yet: it saves what you did", called(action));
    let risks = found.iter().flat_map(|f| f.risks.clone()).chain([Risk::Ruled]).collect();
    Some(Found { title, risks, habit: None, sale: false, ..found.unwrap_or_default() })
}
