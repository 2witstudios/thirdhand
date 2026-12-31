//! What a browser has of its own around a page: its buttons, its field for addresses and its dialogs.

use crate::hands::{App, Kind};
use crate::known::*;
use crate::letters::{readable, spaced};
use crate::names::{self, Answers, answers, known, one};
use crate::phrases::*;
use crate::view::{Control, Id, Role, View};

impl Control {
    /// A browser can put how much memory a tab uses behind its name. It says nothing of the page and changes all the time. A
    /// page's own tab is called what the page says.
    pub fn without_memory(mut self) -> Control {
        let at = self.label.rfind(" - Memory usage - ").filter(|_| self.role == Role::Tab && !self.in_page());
        self.label.truncate(at.unwrap_or(self.label.len()));
        self
    }
}

/// Whether it is called what the page calls itself: the page, its tab, and the browser's window.
pub(crate) fn like_the_page(c: &Control) -> bool {
    c.role == Role::Page || matches!(c.role, Role::Window | Role::Tab) && !c.in_page()
}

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
/// field is called says nothing, since it can be the page's own text, or no name at all. The browser's field for
/// addresses can stand around such a question, and never with its buttons: they are together in something else.
pub(crate) fn asks_with<'v>(app: &App, c: &Control, view: &'v View) -> Option<&'v [Control]> {
    let own = app.kind == Kind::Browser && c.role.writes() && !c.in_page();
    let at = view.controls.iter().position(|o| o.id == c.id).filter(|_| own)?;
    let button = |b: &Control| b.role == Role::Button && !b.in_page();
    let is = |b: &Control, what| button(b) && answers(&b.label) == Some(what);
    let both = |all: &[Control]| {
        [Answers::Agrees, Answers::Refuses].map(|a| all.iter().any(|b| is(b, a))) == [true; 2]
    };
    let around = view.enclosing(at).find(|all| both(all))?;
    let together = |b| view.enclosing(b).find(|all| both(all)).is_some_and(|all| all[0].id == around[0].id);
    let theirs = || (0..view.controls.len()).any(|b| is(&view.controls[b], Answers::Agrees) && together(b));
    // Where the hands tell nothing around the question, it is the field without a name.
    let alone = || c.label.is_empty() || !around.iter().any(|b| button(b) && answers(&b.label).is_none());
    (around[0].role == Role::Dialog || theirs() && alone()).then_some(around)
}

/// Whether a browser's own field is one that a page asks something with.
pub(crate) fn asked(app: &App, c: &Control, view: &View) -> bool {
    asks_with(app, c, view).is_some()
}

/// Whether it speaks of handing over a file.
pub(crate) fn uploads(label: &str) -> bool {
    let words = spaced(&readable(label));
    UPLOADS.has(&words)
}

impl View {
    /// The dialog it is in, if the innermost window around it is one, also if that says nothing.
    pub(crate) fn dialog(&self, id: Id) -> Option<&[Control]> {
        let at = self.controls.iter().position(|c| c.id == id)?;
        let window = self.enclosing(at).find(|all| matches!(all[0].role, Role::Window | Role::Dialog));
        window.filter(|all| all[0].role == Role::Dialog)
    }

    /// With all that is in it.
    pub(crate) fn part(&self, id: Id) -> Option<&[Control]> {
        let all = &self.controls[self.controls.iter().position(|c| c.id == id)?..];
        let inside = all[1..].iter().take_while(|c| c.depth > all[0].depth).count();
        Some(&all[..=inside])
    }
}

/// Whether it is in a browser's own dialog for opening a file, which is chosen there for the website that asked. It is
/// one if something in it is a file, takes the name of one or speaks of handing one over; if there is a list or there are
/// pictures to open or choose from; or if it is called by its button, "Open", and says nothing else. A button alone
/// doesn't make it one: browsers have "Add" for bookmarks and "Open" for other apps.
pub(crate) fn hands_over(app: &App, c: &Control, view: &View) -> bool {
    let Some(dialog) = view.dialog(c.id).filter(|_| app.kind == Kind::Browser && !c.in_page()) else {
        return false;
    };
    // The platform knows it, whatever its button is called, and no page names what closes it.
    if let Some(w) = view.file_windows.iter().find(|w| dialog.iter().any(|o| o.id == w.open)) {
        return c.id == w.open || c.role != Role::Button || answers(&c.label) != Some(Answers::Refuses);
    }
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
