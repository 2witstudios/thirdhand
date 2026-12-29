//! Files on the clipboard. Pasted into a page they go to whoever runs it, so the person is asked, as they are when a page is
//! given a file through the system's own window.

use crate::chord::Chord;
use crate::found::Found;
use crate::guard::{Case, Permit};
use crate::handing::Given;
use crate::hands::{Action, App, Hands, Kind, Menu, MenuItem};
use crate::names;
use crate::reach::{Cursor, Thing, cursor, reach};
use crate::receipt::{Reason, Receipt};
use crate::risk::{Risk, called};
use crate::run::Run;
use crate::table::Table;
use crate::view::{Control, View};
use crate::watch::{Acted, Undone, Watch};

/// What the clipboard has, by the kinds of things it names and never by what they are.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Clipboard {
    /// What sort of thing.
    pub holds: Holds,
    /// Another number each time something is put there. Where that can't be told, another each time it is asked for:
    /// then nothing is pasted into a page.
    pub count: u64,
}

/// What sort of thing is on the clipboard.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Holds {
    /// It can't be told.
    #[default]
    Unknown,
    /// A file, or the promise of one, whatever else there is.
    Files,
    /// Something without a file: text, or a picture that was copied as one.
    Plain,
}

/// What a step that pastes into a page was judged with.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Pastes {
    /// Nothing if the hands don't look at it.
    clipboard: Option<Clipboard>,
    /// Whether it is known to paste. A menu's item can be in a language we don't know.
    sure: bool,
}

const FILE: &str = "a file (it can't be told which) into this page, which gives it to the website";
const UNTOLD: &str = "what is on the clipboard (it can't be told whether that is a file) into this page, which gives it to the website";
const CHANGED: &str =
    "The clipboard changed just then, so it isn't known what was pasted. It may have been a file.";

/// Looks at the clipboard for a step that may paste into a page. Any page in the window counts: what has the cursor can
/// change until the last moment.
pub(crate) fn look(
    hands: &dyn Hands,
    table: &Table,
    app: &App,
    action: &Action,
    view: &View,
) -> Option<Pastes> {
    let by_name = |thing: &Thing| match thing {
        Thing::Used(c) | Thing::Command { option: c, .. } => names::pastes(&c.label),
        Thing::Item(path) => path.last().is_some_and(|l| names::pastes(l)),
        _ => false,
    };
    let keys = table.chord.as_ref().filter(|_| matches!(action, Action::Keys(..) | Action::Menu(_)));
    // On a keyboard for another alphabet the same key has another letter.
    let by_key = keys.is_some_and(|c| (c.cmd || c.ctrl) && (c.is("v") || !c.key.is_ascii()));
    let sure = by_key || reach(app, action, view).iter().any(by_name);
    let may = sure || matches!(action, Action::Menu(_)) && table.beside_paste;
    (may && page(app, view)).then(|| Pastes { clipboard: hands.clipboard(), sure })
}

fn page(app: &App, view: &View) -> bool {
    let shows = app.kind == Kind::Browser || view.controls.iter().any(Control::in_page);
    // What has the cursor can be on one that wasn't read. One that is missing is there all the same.
    let unread = || view.partial() && !matches!(cursor(view), Cursor::In(_));
    shows || !view.pageless.is_empty() || unread()
}

impl Run<'_> {
    /// Whether a menu's item may be one that pastes into a page, though its name says nothing to us: it is in the menu where
    /// the one for those keys is, and that has no name we know either.
    pub(crate) fn beside_paste(&mut self, item: &MenuItem) -> Result<bool, Receipt> {
        let named = |of: &MenuItem, known: fn(&str) -> bool| of.path.last().is_some_and(|l| known(l));
        if named(item, names::harmless) || !page(&self.watch.app, &self.seen) {
            return Ok(false);
        }
        let keys = Chord { cmd: true, key: "v".to_owned(), ..Chord::default() };
        let those = self.watch.menu(Menu::Keys(&keys))?;
        Ok(those.iter().any(|one| !named(one, names::pastes) && one.path.first() == item.path.first()))
    }
}

/// What a step comes to that may paste a file into a page. Which file it is nobody can say, so no yes to it lasts.
pub(crate) fn note(table: &Table, case: &Case<'_>, found: Option<Found>) -> Option<Found> {
    let Some(Pastes { clipboard, sure }) = table.pastes.get() else { return found };
    let holds = clipboard.unwrap_or_default().holds;
    if holds == Holds::Plain {
        return found;
    }
    let what = if holds == Holds::Files { FILE } else { UNTOLD };
    let title = match case.action {
        Action::Keys(..) | Action::Menu(_) if sure => format!("paste {what}"),
        _ => format!("{}, which {} {what}", called(&case.action), if sure { "pastes" } else { "may paste" }),
    };
    let found = found.unwrap_or_default();
    let risks = [&[Risk::Upload], &found.risks[..]].concat();
    let page = match cursor(case.view) {
        Cursor::In(c) if c.in_page() => Some(c.place),
        _ => None,
    };
    let given = Some(Given { files: None, page, button: String::new() });
    Some(Found { risks: Found::all(risks, String::new())?.risks, title, habit: None, given, ..found })
}

impl Watch<'_> {
    /// What it would paste, if that is still what it was judged with. Asked right before it is done.
    pub(crate) fn as_copied(&self, permit: &Permit) -> Result<Option<Pastes>, Undone> {
        match permit.pastes() {
            Some(Pastes { clipboard, .. }) if self.hands.clipboard() != clipboard => Err(Undone::Changed),
            pastes => Ok(pastes),
        }
    }
}

/// An app takes what is on the clipboard a moment after it was told to. If that changed meanwhile, nobody knows what went
/// in, whatever is seen of it.
pub(crate) fn pasted(hands: &dyn Hands, acted: &Acted, receipt: Receipt) -> Receipt {
    match acted.pastes {
        // What isn't known to paste can be what copied something.
        Some(Pastes { clipboard, sure: true }) if hands.clipboard() != clipboard => {
            Receipt::Sent(Reason::new(CHANGED).done().stopping())
        }
        _ => receipt,
    }
}
