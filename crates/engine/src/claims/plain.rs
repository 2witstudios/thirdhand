//! What an agent may send to a window before it used anything there, as "save this" is ordinary work: a few keys, and the menu items that act
//! neither on the cursor nor on what is chosen. The guard judges them as ever; this says only that they may go.

use crate::chord::Chord;
use crate::hands::{Kind, Moment};
use crate::known::{EDITS, FORMATS, INSERTS, SUBSTITUTES, UNDOES};
use crate::letters::{readable, spaced};

/// What a platform knows of the window right before such a key or item goes.
#[derive(Clone, Copy, Debug)]
pub struct Plainly {
    /// When the agent last looked at this very window, if it still has the same title and the same tab up.
    pub looked: Option<Moment>,
    /// The app says what has the cursor. In front only, most of them. An item doesn't ask for it.
    pub told: bool,
    /// The person is in that window now: it is in front, and not by the agent's doing.
    pub theirs: bool,
}

/// Whether a key is one of these: they save, or only open something. Ask it before [`plain_item`], as Find often stands in the Edit menu.
/// Ctrl+F forwards the chosen message in some mail programs.
pub fn plain_key(chord: &Chord, kind: Kind) -> bool {
    let only = (chord.cmd || chord.ctrl) && !chord.alt;
    let one = |keys: &[&str]| keys.contains(&&*chord.key);
    only && (one(&["s"]) || !chord.shift && (one(&["p", "o", "n"]) || one(&["f"]) && kind != Kind::Messenger))
}

/// Whether a menu's item is one of these. `own`: the keys it shows. `beside`: those of all that stands in the same menu of the bar. They tell
/// the menu for editing in any language.
pub fn plain_item(path: &[String], own: Option<&Chord>, beside: &[Chord]) -> bool {
    let edits = |c: &Chord| (c.cmd || c.ctrl) && !c.alt && ["x", "c", "v", "z", "y", "a"].contains(&&*c.key);
    let closes = |c: &Chord| (c.cmd || c.ctrl) && (["w", "q", "f4"].contains(&&*c.key));
    let on_text = |p: &String| [&EDITS, &FORMATS, &INSERTS].iter().any(|l| l.names(p));
    let begins = |p: &String| {
        let words = spaced(&readable(p));
        [&UNDOES, &SUBSTITUTES].iter().any(|l| l.all().any(|e| words[1..].starts_with(&format!("{e} "))))
    };
    path.len() > 1
        && !path.iter().any(|p| p.trim().is_empty() || on_text(p) || begins(p))
        && !own.is_some_and(|c| edits(c) || closes(c) || c.puts())
        && !beside.iter().any(|c| c.is("v") && edits(c))
}
