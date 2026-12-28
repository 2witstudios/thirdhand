//! What an agent may send to a window before it used anything there, as "save this" is ordinary work: keys and menu items that put in
//! no text, take none out, and act on nothing that is chosen.

use super::Cursor;
use crate::chord::Chord;
use crate::hands::Moment;
use crate::known::{FILES, LOOKING};

/// What a platform knows of the window right before such a key or item goes.
#[derive(Clone, Copy, Debug)]
pub struct Plainly {
    /// When the agent's call began.
    pub call: Moment,
    /// The app says what has the cursor. In front only, most of them.
    pub told: bool,
    /// The person is in that window now: it is in front, and not by the agent's doing.
    pub theirs: bool,
}

/// Whether a key is one of these, with the cursor there. What an app's own shortcut does nobody knows, so only those count that mean the same
/// everywhere. A held Shift chooses text, and Tab is put into one.
pub fn plain_key(chord: &Chord, cursor: Cursor) -> bool {
    let function =
        chord.key.len() > 1 && chord.key.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok());
    let moves = ["left", "right", "up", "down", "home", "end", "pageup", "pagedown", "escape"];
    if chord.commands() {
        return !chord.alt && ["s", "p", "o", "n", "f"].contains(&&*chord.key);
    }
    !chord.shift && (function || moves.contains(&&*chord.key) || chord.is("tab") && cursor == Cursor::Free)
}

/// Whether a menu's item is one of these: those about the open file, and those that only show something.
pub fn plain_item(path: &[String]) -> bool {
    path.len() > 1 && (FILES.names(&path[0]) || LOOKING.names(&path[0]))
}
