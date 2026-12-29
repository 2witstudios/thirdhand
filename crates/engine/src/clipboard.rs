//! Files on the clipboard. Pasted into a page they go to whoever runs it, and giving a website a file is for the person to
//! say. A paste can't ask that yet, so it isn't done.

use crate::deed::{No, deed};
use crate::guard::Permit;
use crate::hands::{Action, App, Kind, Menu, Moment};
use crate::names;
use crate::reach::{Cursor, Thing, cursor, reach};
use crate::receipt::{Reason, Receipt};
use crate::rules::{Answer, What};
use crate::table::{Button, Deed, FILES, Table};
use crate::view::{Control, View};
use crate::watch::{Acted, Undone, Watch};

/// What the clipboard has, by the kinds of things it names and never by what they are.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Clipboard {
    /// What sort of thing.
    pub holds: Holds,
    /// Another number each time something is put there.
    pub count: u64,
}

/// What sort of thing is on the clipboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Holds {
    /// It can't be told.
    #[default]
    Unknown,
    /// A file, or the promise of one, whatever else there is.
    Files,
    /// Something without a file: text, or a picture that was copied as one.
    Plain,
}

/// Leave for a step that pastes into a page, or may.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pastes {
    /// Whether a file may go there without a question.
    files: bool,
    /// Whether it is known to paste. A menu's item can be in a language we don't know.
    sure: bool,
}

const HELD: &str = "The clipboard holds a file";
const UNTOLD: &str = "It can't be told whether the clipboard holds a file";
const INSTEAD: &str = "and pasted here the page would get it without the person having been asked. To give it a file, use the page's own button for choosing one. To put in text, type it into the field.";
const CHANGED: &str =
    "The clipboard changed just then, so it isn't known what was pasted. It may have been a file.";

/// What a step may paste into a page. Any page in the window counts: what has the cursor can change until the last moment.
pub(crate) fn pastes(table: &Table, app: &App, action: &Action, view: &View) -> Option<Pastes> {
    let by_name = |thing: &Thing| match thing {
        Thing::Used(c) | Thing::Command { option: c, .. } => names::pastes(&c.label),
        Thing::Item(path) => path.last().is_some_and(|l| names::pastes(l)),
        _ => false,
    };
    let chord = table.chord.as_ref();
    // On a keyboard for another alphabet the same key has another letter.
    let by_key = chord.is_some_and(|c| (c.cmd || c.ctrl) && (c.is("v") || !c.key.is_ascii()));
    let sure = by_key || reach(app, action, view).iter().any(by_name);
    let may = sure || matches!(action, Action::Menu(_)) && chord.is_none();
    // What has the cursor can be on one that wasn't read.
    let unread = || view.partial() && !matches!(cursor(view), Cursor::In(_));
    let page = app.kind == Kind::Browser || view.controls.iter().any(Control::in_page) || unread();
    (may && page).then(|| {
        let whats = vec![What::Upload];
        let gives = Deed { whats, gives: true, button: Button::default(), ..deed(app, action, view, None) };
        Pastes { files: table.rule(&gives).answer == Answer::Allow, sure }
    })
}

impl Watch<'_> {
    /// Refuses to paste a file into a page, or what may be one. Asked right before it is done; what it gives is for
    /// [`pasted`](Self::pasted).
    pub(crate) fn may_paste(&self, permit: &Permit, until: Moment) -> Result<Option<u64>, Undone> {
        let Some(Pastes { files, sure }) = permit.pastes() else { return Ok(None) };
        let Clipboard { holds, count } = self.hands.clipboard();
        if holds != Holds::Plain && !files && (sure || self.beside_paste(permit.action(), until)) {
            let what = if holds == Holds::Files { HELD } else { UNTOLD };
            return Err(Undone::Never(No::new(format!("{what}, {INSTEAD}"), FILES)));
        }
        Ok(sure.then_some(count))
    }

    /// Whether a menu's item may be one that pastes, though its name says nothing to us: it is in the menu where the one
    /// for those keys is, and that has no name we know either.
    fn beside_paste(&self, action: &Action, until: Moment) -> bool {
        let Action::Menu(item) = action else { return false };
        let keys = crate::chord::Chord { cmd: true, key: "v".to_owned(), ..Default::default() };
        let known = |path: &[String]| path.last().is_some_and(|l| names::pastes(l));
        self.hands.menu(&self.app, Menu::Keys(&keys), until).map_or(true, |found| {
            found.iter().any(|one| !known(&one.path) && one.path.first() == item.path.first())
        })
    }

    /// An app takes what is on the clipboard a moment after it was told to. If that changed meanwhile, nobody knows what
    /// went in, whatever is seen of it.
    pub(crate) fn pasted(&self, acted: &Acted, receipt: Receipt) -> Receipt {
        match acted.pasted {
            Some(count) if self.hands.clipboard().count != count => {
                Receipt::Sent(Reason::new(CHANGED).done().stopping())
            }
            _ => receipt,
        }
    }
}
