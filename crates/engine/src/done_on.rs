//! Where a step is done: on which website, or in the app itself. A browser's own buttons and keys are about the page that
//! their window shows, and where it shows none nobody can tell whose that is.

use crate::asking::about;
use crate::handing::around;
use crate::hands::{Action, App, Kind, Scope};
use crate::known::{LEAVES, ON_PAGE};
use crate::lacks::{ends_all, minimised, not_done};
use crate::list::distinct;
use crate::names::pastes;
use crate::own::asked;
use crate::phrases::{OPENS_ANEW, RELOADS};
use crate::place::{Place, Site};
use crate::reach::{Cursor, Thing, blind, cursor, reach};
use crate::receipt::{Receipt, failed};
use crate::run::Run;
use crate::view::{Control, FileWindow, Role, View};

/// Where a step is done: wherever anything is that it reaches. What isn't a control is where the cursor is. Without
/// a cursor it is the page that the window shows; with one that can't be seen, a page that can't be told.
pub(crate) fn places(app: &App, action: &Action, view: &View) -> Vec<Place> {
    let things = reach(app, action, view);
    let mut on = seen(app, action, &things, view);
    if missing(app, action, &things, &on, view) {
        on.push(Place::page("", None));
    }
    distinct(on)
}

/// The websites among those.
pub(crate) fn sites(app: &App, action: &Action, view: &View) -> Vec<Site> {
    places(app, action, view).iter().flat_map(Place::sites).cloned().collect()
}

fn missing(app: &App, action: &Action, things: &[Thing], on: &[Place], view: &View) -> bool {
    let reloads = |thing: &Thing| match thing {
        Thing::Used(c) => RELOADS.names(&c.label),
        Thing::Item(path) => path.last().is_some_and(|l| RELOADS.names(l)),
        _ => false,
    };
    // In any other app too, a key or a menu item goes into a page that isn't told if the cursor may be in there.
    let into = || {
        let at = cursor(view);
        on_cursor(action) && (at == Cursor::Nowhere || blind(&at)) && undrawn(action, view).is_some()
    };
    (app.kind == Kind::Browser && on.iter().any(own_or_untold) || into())
        // Nor is anything that reaches nothing. An empty browser is loaded again as it is, and not one whose page is only not told.
        && (undrawn(action, view).is_some() || !things.iter().all(reloads))
        && !lets_be(app, action, things, view)
        && windows(action, view).iter().any(|window| shown(window, action, view).is_empty())
}

/// Whether it is in no page, or in one that can't be told.
fn own_or_untold(p: &Place) -> bool {
    p.sites().first().is_none_or(|s| **s == Site::Untold)
}

fn seen(app: &App, action: &Action, things: &[Thing], view: &View) -> Vec<Place> {
    // A window or a frame that is all an app names is shown with whatever page is in it.
    let inside = |c: &Control| c.in_page() || c.role.acts();
    let itself = || match (action, action.control().filter(|c| inside(c))) {
        (_, Some(c)) => view.get(c.id).unwrap_or(c).place.clone(),
        (Action::Menu(_) | Action::Keys(..), None) => match cursor(view) {
            Cursor::In(c) if inside(&c) => c.place,
            Cursor::Unseen if view.controls.iter().any(Control::in_page) => Place::page("", None),
            // In a browser that is what its windows show, below.
            _ if app.kind == Kind::Browser => Place::App,
            _ => about(app, action, view)
                .iter()
                .map(|c| &c.place)
                .find(|p| p.is_page())
                .cloned()
                .unwrap_or_default(),
        },
        _ => Place::App,
    };
    let mut on: Vec<Place> = Vec::new();
    for thing in things {
        let controls = thing.controls();
        on.extend(controls.is_empty().then(itself));
        on.extend(controls.into_iter().map(|c| c.place.clone()));
    }
    on.extend(things.is_empty().then(itself));
    if app.kind == Kind::Browser && on.iter().all(own_or_untold) && !lets_be(app, action, things, view) {
        on.extend(windows(action, view).into_iter().flat_map(|window| shown(window, action, view)));
    }
    on
}

/// What it is done to, or else what has the cursor.
fn used(action: &Action, view: &View) -> Option<Control> {
    let on = action.control().map(|c| view.get(c.id).unwrap_or(c).clone());
    on.or_else(|| if let Cursor::In(c) = cursor(view) { Some(c) } else { None })
}

/// Whether it reaches every window, as quitting does. What a page calls so is only about that page.
fn everywhere(action: &Action, view: &View) -> bool {
    let named = match action {
        Action::Keys(chord, _) if chord.commands() => {
            return chord.key == "q" || chord.key == "w" && chord.alt;
        }
        Action::Menu(item) => item.path.last().is_some_and(|l| ends_all(l)),
        Action::Pick { option, .. } => !option.in_page() && ends_all(&option.label),
        _ => false,
    };
    let on = used(action, view).filter(|c| !c.in_page() && !c.role.writes());
    let says = |c: &Control| !c.in_page() && ends_all(&c.label);
    named || on.is_some_and(|c| says(&c) || view.dialog(c.id).is_some_and(|all| all.iter().any(says)))
}

/// The windows that a browser's own buttons, menus and keys can be about: the one they or the cursor are in, or else any.
pub(crate) fn windows<'v>(action: &Action, view: &'v View) -> Vec<&'v [Control]> {
    // Where the page of any isn't told, what ends them all counts that one, too.
    if view.undrawn().is_some() && everywhere(action, view) {
        return view.controls.chunk_by(|_, next| next.depth > 0).collect();
    }
    let id = used(action, view).map(|c| c.id);
    let all = || view.controls.chunk_by(|_, next| next.depth > 0);
    let its = all().find(|window| window.iter().any(|c| Some(c.id) == id));
    // Without either it isn't one that is minimised, beside another.
    let open = || all().filter(|window| !minimised(view.why(window))).collect::<Vec<_>>();
    let any = || Some(open()).filter(|open| !open.is_empty()).unwrap_or_else(|| all().collect());
    its.map_or_else(any, |window| vec![window])
}

/// Why the page that it is about isn't told, if that is there and could be old. A menu's window has none, and is another's.
pub(crate) fn undrawn(action: &Action, view: &View) -> Option<&'static str> {
    let its = windows(action, view);
    let why = its.iter().find_map(|window| view.why(window));
    let paged = |window: &&[Control]| window.iter().any(Control::in_page);
    let others = || view.pageless.iter().filter_map(|(_, why)| *why).find(|why| !minimised(Some(*why)));
    // A press that looks around in a window for files is for the page that asked. If that one is told, no other counts.
    // Two pages whose website nobody can tell are never the same one.
    let known = |page: &Place| page.sites().iter().all(|site| matches!(site, Site::Host(_)));
    let told = |page: &Place| known(page) && view.controls.iter().any(|c| c.place == *page);
    let asked = || around(action, view).is_some_and(|(window, _)| window.page.iter().any(told));
    why.or_else(|| if its.iter().any(paged) || asked() { None } else { others() })
}

/// What is said once a page that a step was about isn't told any more. That it isn't there now is nothing that changed.
pub(crate) fn went(action: &Action, view: &View) -> Option<String> {
    undrawn(action, view).and_then(|_| view.undrawn())
}

/// The pages that a window shows. In a window for files it is the page that asked, for what that asks with alone: a key in
/// the list there deletes a file of the person's.
fn shown(window: &[Control], action: &Action, view: &View) -> Vec<Place> {
    let on = used(action, view);
    let within = |w: &&FileWindow| {
        let dialog = view.dialog(w.open).unwrap_or_default();
        on.as_ref().is_some_and(|on| dialog.iter().any(|c| c.id == on.id))
    };
    if let (Some(w), Some(on)) = (view.file_windows.iter().find(within), &on) {
        return w.page.iter().filter(|_| w.asks_with(on, view)).cloned().collect();
    }
    // Without a cursor it can be in there as well as on the page behind.
    if on.is_none() && view.file_windows.iter().any(|w| window.iter().any(|c| c.id == w.open)) {
        return Vec::new();
    }
    let pages = window.iter().map(|c| &c.place).filter(|p| p.pages().len() == 1);
    distinct(pages.cloned())
}

/// Whether a browser's page has nothing to do with it: it goes somewhere else, or only moves the cursor. One that can't be
/// told now isn't left or closed either: what was typed there would be lost, and nobody could be told what.
fn lets_be(app: &App, action: &Action, things: &[Thing], view: &View) -> bool {
    let stays = undrawn(action, view).is_some();
    match action {
        Action::Start(_) | Action::Front | Action::Focus(_) | Action::Fold(_) => true,
        Action::Write(c, _) => {
            !stays && !ON_PAGE.names(&c.label) && !asked(app, c, view) && view.dialog(c.id).is_none()
        }
        Action::Keys(chord, _) if chord.commands() && matches!(&*chord.key, "t" | "n" | "l") => true,
        Action::Keys(chord, _) if chord.commands() && chord.key == "w" => !stays,
        _ => {
            let leaves = |l: &String| if stays { OPENS_ANEW.names(l) } else { LEAVES.names(l) };
            let one = |thing: &Thing| match thing {
                Thing::Address(c) => !stays && view.dialog(c.id).is_none(),
                Thing::Used(c) | Thing::Chosen(c) => c.role == Role::Tab || leaves(&c.label),
                Thing::Item(path) => path.last().is_some_and(leaves),
                _ => false,
            };
            !things.is_empty() && things.iter().all(one)
        }
    }
}

/// Whether it puts in text where the cursor is or takes some out, and so has to know where that is.
pub(crate) fn puts(action: &Action) -> bool {
    match action {
        Action::Keys(chord, _) => chord.puts(),
        Action::Menu(item) => item.path.last().is_some_and(|l| pastes(l)),
        Action::Press(c) => pastes(&c.label),
        Action::Pick { of, option } => of.role == Role::MenuButton && pastes(&option.label),
        _ => false,
    }
}

/// Why no key puts in text or takes some out, and what works instead.
pub(crate) const UNTOLD: &str = "It can't be told what the cursor is in, so no text is put in or taken out there. Click the control first, or use a menu item. If the window shows no control, only a menu item works.";

/// Whether it is done to whatever has the cursor.
pub(crate) fn on_cursor(action: &Action) -> bool {
    matches!(action, Action::Keys(..) | Action::Menu(_)) || puts(action)
}

impl Run<'_> {
    /// Whether a step is about a page that its window doesn't show. It may still be loading, or have asked something.
    /// It isn't done if that page is only not told, as it could be old.
    pub(crate) fn page_missing(&self, action: &Action) -> Result<bool, Receipt> {
        let (app, view) = (&self.watch.app, &self.seen);
        let things = reach(app, action, view);
        let missing = missing(app, action, &things, &seen(app, action, &things, view), view);
        let why = undrawn(action, view).filter(|_| missing);
        why.map_or(Ok(missing), |why| Err(failed(not_done(why, view.instead))))
    }

    /// Waits for the page that a browser's own button or key is about. Not for ever: some windows never show one, and then
    /// nobody can tell which website it is.
    pub(crate) fn page_shown(&mut self, action: &Action) -> Result<(), Receipt> {
        let (began, limits) = (self.watch.now(), &self.watch.limits);
        let (soon, busy) = (began + limits.prove, began + limits.busy);
        while self.page_missing(action)? {
            let end = if self.seen.loading { busy } else { soon };
            if self.watch.now() >= end {
                break;
            }
            self.watch.pause(end)?;
            self.look(Scope::Visible)?;
        }
        Ok(())
    }
}
