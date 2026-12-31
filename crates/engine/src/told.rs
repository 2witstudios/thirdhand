//! What an agent may hear of a window. Of a website that isn't allowed it is the name and nothing else: not what is on
//! the page, nor what a browser says of it in a title, a tab or its address field.
//!
//! The person is asked by the whole window. Whatever an agent reads is made from [`Told`].

use std::collections::{HashMap, HashSet};
use std::ops::Deref;

use crate::hands::{App, Kind};
use crate::list::distinct;
use crate::own;
use crate::place::{Place, Site};
use crate::receipt::{Receipt, failed};
use crate::report::fitting;
use crate::rules::{Answer, By, What};
use crate::table::{Deed, Ruling, Table, sites};
use crate::view::{Control, FileWindow, Id, Role, View};
use crate::watch::Seen;

/// Characters for the names of websites that aren't shown.
const NAMED: usize = 1_000;

/// Of a window for files whose content is left out.
const UNTOLD: &str = "What the window for files shows isn't told, since the person hasn't let you look through it. To ask them, click \
    its row without a name if it has one, or have them choose the file themselves.";

/// A window without what the agent may not hear of it.
#[derive(Clone, Debug)]
pub(crate) struct Told {
    view: View,
    /// The websites that are there by name only, and what the rules say of them. The page of the window in use first.
    pub(crate) withheld: Vec<Withheld>,
    /// The rules that let the other pages be read.
    pub(crate) by: Vec<By>,
    /// Whether that is all there is.
    pub(crate) whole: bool,
    /// What is said if what a window for files shows was left out.
    unlooked: Option<&'static str>,
}

/// A page that is there by name only.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Withheld {
    pub(crate) place: Place,
    pub(crate) ruling: Ruling,
}

impl Deref for Told {
    type Target = View;
    fn deref(&self) -> &View {
        &self.view
    }
}

/// Being on a website, and reading it.
pub(crate) fn reading(app: &App, place: &Place) -> Deed {
    let sites = sites(app, place);
    Deed { app: app.key.clone(), sites, whats: vec![What::See], ..Deed::default() }
}

/// Whether a browser may say what a page is called without saying whose it is.
pub(crate) fn names_pages(app: &App, table: &Table) -> bool {
    let unknown = Deed { sites: vec![Site::Untold], ..reading(app, &Place::App) };
    app.kind != Kind::Browser || table.opens_all(&unknown)
}

impl Told {
    pub(crate) fn of(seen: &Seen, app: &App, table: &Table) -> Told {
        let mut known: Vec<(Place, Option<Place>)> = Vec::new();
        let mut withheld: Vec<Withheld> = Vec::new();
        let mut by: Vec<By> = Vec::new();
        // The outermost page around a control that isn't allowed, if there is one.
        let mut veil = |place: &Place| {
            if let Some((_, page)) = known.iter().find(|(p, _)| p == place) {
                return page.clone();
            }
            let hidden = place.pages().into_iter().find_map(|page| {
                let ruling = table.rule(&reading(app, &page));
                if ruling.answer == Answer::Allow {
                    by.extend(ruling.by.iter().cloned());
                }
                (ruling.answer != Answer::Allow).then_some(Withheld { place: page, ruling })
            });
            let page = hidden.as_ref().map(|h| h.place.clone());
            withheld.extend(hidden.filter(|h| !withheld.contains(h)));
            known.push((place.clone(), page.clone()));
            page
        };
        let mut controls: Vec<Control> = Vec::with_capacity(seen.controls.len());
        let mut last = None;
        for c in &seen.controls {
            let hidden = if c.in_page() { veil(&c.place) } else { None };
            if hidden.is_none() {
                controls.push(c.clone());
            } else if last != hidden {
                // Only that it is there.
                let place = hidden.clone().unwrap_or_default();
                controls.push(Control {
                    id: c.id,
                    role: Role::Page,
                    depth: c.depth,
                    place,
                    ..Control::default()
                });
            }
            last = hidden;
        }
        // A browser's window that shows no page can speak of any.
        if app.kind == Kind::Browser
            && !seen.controls.is_empty()
            && !seen.controls.iter().any(Control::in_page)
        {
            veil(&Place::page("", None));
        }
        let mut view = View { controls, ..View::clone(seen) };
        let shown = shown(seen, app, table);
        hush(&mut view, &withheld, app, names_pages(app, table), &shown);
        let unlooked = veil_files(&mut view, seen, app, table);
        let whole = view.controls == seen.controls;
        Told { view, withheld, by: distinct(by), whole, unlooked }
    }

    /// Whether the person can be asked about this page. Not if it isn't there because it could be old. Another window's is.
    pub(crate) fn can_ask(&self, page: &Place) -> bool {
        self.undrawn().is_none() || self.controls.iter().any(|c| c.place == *page)
    }

    /// The page to ask the person for: the one whose website is named, or the window's own if none is.
    pub(crate) fn asks_for(&self, named: Option<&str>) -> Option<Place> {
        let named = named.map(str::trim).filter(|n| !n.is_empty());
        let this = named.and_then(|name| self.withheld.iter().find(|w| w.place.is_called(name)));
        let own = || self.withheld.iter().find(|w| w.place.pages().len() == 1);
        let page = this.or_else(|| own().filter(|w| w.ruling.answer == Answer::Ask));
        page.map(|w| w.place.clone()).filter(|page| self.can_ask(page))
    }

    /// Leaves only what is at the place that the person was asked about, or lies in it. For a window's own page that is all.
    pub(crate) fn only(&mut self, page: &Place) -> Result<(), Receipt> {
        self.view.controls.retain(|c| page.pages().len() == 1 || c.place.pages().contains(page));
        let any = (!self.controls.is_empty()).then_some(());
        any.ok_or_else(|| failed("That page isn't told now. Look again."))
    }

    /// What the agent is told of the pages that it can't see.
    pub(crate) fn notice(&self) -> Option<String> {
        let mut names: [Vec<String>; 2] = Default::default();
        for w in self.withheld.iter().filter(|w| self.can_ask(&w.place)) {
            let sites = w.place.sites();
            let name = sites.first().map(ToString::to_string).unwrap_or_default();
            names[usize::from(w.ruling.answer == Answer::Never)].push(name);
        }
        // A page can have any number of others in it.
        let [ask, never] = names.map(|all| {
            let all = distinct(all);
            let shown = fitting(all.iter(), NAMED);
            let more = all.len() - shown;
            let more = (more > 0).then(|| format!("{more} more"));
            all[..shown].iter().cloned().chain(more).collect::<Vec<_>>().join(", ")
        });
        let mut all = Vec::new();
        if !ask.is_empty() {
            all.push(format!(
                "Not shown, since the person hasn't allowed it yet: {ask}. To ask them, look with the name as the `filter`."
            ));
        }
        if !never.is_empty() {
            all.push(format!("Not shown, and not allowed: {never}."));
        }
        all.extend(self.unlooked.map(str::to_owned));
        (!all.is_empty()).then(|| all.join("\n"))
    }
}

/// How much of a control in a window for files is told.
enum Shown {
    All,
    /// That it is there, and not what it holds.
    Unread,
    /// That it is around something.
    Frame,
    Nothing,
}

/// What an agent that may use only some websites is told of a window in which one of those asks for a file: the field for
/// its name and the buttons that open and refuse. All else in there is the person's: their files and folders, and what they
/// or another agent typed.
fn shown(seen: &View, app: &App, table: &Table) -> HashMap<Id, Shown> {
    let may = |page: &Place| {
        page.pages().iter().all(|page| table.rule(&reading(app, page)).answer == Answer::Allow)
    };
    let its_own =
        |c: &Control| table.typist().is_some_and(|(jobs, agent)| jobs.has_typed(agent, c.id, &c.value));
    let windows = seen.file_windows.iter().filter(|w| w.page.as_ref().is_some_and(may));
    let of = |w: &FileWindow| {
        let how = |c: &Control| match c.role {
            _ if Some(c.id) == w.field && !its_own(c) => Shown::Unread,
            _ if w.asks_with(c, seen) => Shown::All,
            Role::Dialog => Shown::Frame,
            _ => Shown::Nothing,
        };
        let all = seen.dialog(w.open).unwrap_or_default().iter();
        all.map(|c| (c.id, how(c))).collect::<Vec<_>>()
    };
    windows.flat_map(of).collect()
}

/// Takes out what a window for files shows that was brought somewhere for an agent, as long as the person hasn't let this one
/// look through it: it would read a folder that nobody showed it, and where a link leads. One row stays, without a name, for
/// a click to ask them. Gives what is said of it.
///
/// It goes by the window itself: that the platform doesn't say this once that it is one for files, or which button opens, tells
/// nothing. Where a look was cut before it, all dialogs of the app are left out until one shows that none is there.
fn veil_files(view: &mut View, seen: &View, app: &App, table: &Table) -> Option<&'static str> {
    let mut said = None;
    for mut one in table.steered().into_iter().filter(|one| one.run == app.run) {
        let panel = seen.part(one.panel).or_else(|| seen.get(one.open).map(|c| seen.around(c.id)));
        let dialog = |c: &Control| c.role == Role::Dialog || seen.dialog(c.id).is_some();
        one.lost = panel.is_none() && (one.lost || seen.cut);
        let there = panel.is_some()
            || one.lost && (seen.cut || seen.controls.iter().any(|c| !c.in_page() && dialog(c)));
        table.notes(one, there);
        let its = |c: &Control| panel.is_some_and(|all| all.iter().any(|o| o.id == c.id));
        let window = seen.file_windows.iter().find(|w| seen.get(w.open).is_some_and(its));
        let page = window.and_then(|w| w.page.clone()).unwrap_or_else(|| Place::page("", None));
        let gives = Deed { whats: vec![What::Upload], gives: true, ..reading(app, &page) };
        let lets = table.lets(window.map_or(one.open, |w| w.open));
        if !there || lets || table.rule(&gives).answer == Answer::Allow {
            continue;
        }
        let shows = |c: &Control| window.is_some_and(|w| w.rows.contains(&c.id) || w.folders.contains(&c.id));
        let row = seen.controls.iter().find(|c| shows(c)).map(|c| c.id);
        view.controls.retain_mut(|c| {
            let hidden = !c.in_page() && (its(c) || one.lost && dialog(c));
            if !hidden || window.is_some_and(|w| w.asks_with(c, seen)) {
                return true;
            }
            said = Some(UNTOLD);
            *c = Control { id: c.id, role: c.role, depth: c.depth, ..Control::default() };
            c.role == Role::Dialog || Some(c.id) == row
        });
    }
    said
}

/// Takes out what an app itself says of pages. What stands outside the page in a browser can be of any other: its
/// history, bookmarks, tabs and downloads, whatever they are made of. So there only what is known to be the browser's
/// own is told, unless every page may be read; and in a window that shows a page that is withheld not even whether it
/// is on, or that there is a dialog, which that page may have opened.
fn hush(view: &mut View, withheld: &[Withheld], app: &App, names: bool, shown: &HashMap<Id, Shown>) {
    let browser = app.kind == Kind::Browser;
    // What a page asks there can call the field an address too.
    let asked: HashSet<Id> =
        view.controls.iter().filter(|c| own::asked(app, c, view)).map(|c| c.id).collect();
    let mut gone: HashSet<Id> = HashSet::new();
    for window in view.controls.chunk_by_mut(|_, next| next.depth > 0) {
        // What it says is of the page itself, and not of a frame in it.
        let of = |c: &Control| c.place.pages().len() == 1 && withheld.iter().any(|w| w.place == c.place);
        let hidden = !withheld.is_empty() && (window.iter().any(of) || !window.iter().any(Control::in_page));
        let pages = window.iter().filter(|c| !hidden && c.in_page() && !of(c));
        let told: HashSet<String> = pages.flat_map(|c| c.place.sites()).map(ToString::to_string).collect();
        let mut tab: Option<(u8, bool)> = None;
        // Inside something that is left out, and inside a dialog that a page which is told has opened.
        let (mut out, mut asks): (Option<u8>, Option<u8>) = (None, None);
        for c in window.iter_mut().filter(|c| !c.in_page()) {
            out = out.filter(|depth| c.depth > *depth);
            asks = asks.filter(|depth| c.depth > *depth);
            if let Some(shown) = shown.get(&c.id).filter(|_| !hidden && !names) {
                match shown {
                    Shown::All => {}
                    Shown::Unread => c.value.clear(),
                    Shown::Frame => c.label.clear(),
                    Shown::Nothing => drop(gone.insert(c.id)),
                }
                continue;
            }
            if c.role == Role::Tab {
                tab = Some((c.depth, c.selected && !hidden));
            } else if tab.is_some_and(|(depth, _)| c.depth <= depth) {
                tab = None;
            }
            if c.role == Role::Dialog && c.label.split_whitespace().any(|word| told.contains(word)) {
                asks = asks.or(Some(c.depth));
            }
            let other = !names && tab.is_some_and(|(_, told)| !told);
            // By its whole name: a page can call itself "View" and whatever it likes.
            let own = if c.role.writes() {
                own::address(&c.label) && !asked.contains(&c.id)
            } else {
                c.role.acts() && c.role != Role::Tab && own::everyday(&c.label)
            };
            let shut = hidden || !names && asks.is_none();
            let frame = matches!(c.role, Role::Window | Role::Tab | Role::Group);
            let left_out = match c.role {
                Role::Dialog => hidden,
                _ => browser && shut && !own && !frame && tab.is_none(),
            };
            if left_out && out.is_none() {
                out = Some(c.depth);
            }
            if out.is_some() {
                gone.insert(c.id);
                continue;
            }
            // The title of the window is that of the page it shows.
            let title = c.role == Role::Window || c.role == Role::Tab || tab.is_some();
            if other || hidden && !own || browser && shut && !own && !title {
                c.label.clear();
            }
            if other || hidden || browser && shut && !title && !c.role.writes() {
                c.value.clear();
            }
            if other || hidden {
                // Whether there is a next match says whether there is one.
                c.disabled = false;
                c.tick = None;
                c.selected &= c.role == Role::Tab;
            }
        }
        if hidden {
            view.files.clear();
        }
    }
    view.controls.retain(|c| !gone.contains(&c.id));
}
