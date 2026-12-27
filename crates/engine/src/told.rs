//! What an agent may hear of a window. Of a website that isn't allowed it is the name and nothing else: not what is on
//! the page, nor what a browser says of it in a title, a tab or its address field.
//!
//! The person is asked by the whole window. Whatever an agent reads is made from [`Told`].

use std::collections::HashSet;
use std::ops::Deref;

use crate::hands::{App, Kind};
use crate::names;
use crate::place::{Place, Site};
use crate::rules::{Answer, What};
use crate::table::{Button, Deed, Ruling, Table, sites};
use crate::view::{Control, Id, Role, View};
use crate::watch::Seen;

/// A window without what the agent may not hear of it.
#[derive(Clone, Debug)]
pub(crate) struct Told {
    view: View,
    /// The websites that are there by name only, and what the rules say of them. The page of the window in use first.
    pub(crate) withheld: Vec<Withheld>,
    /// The rules that let the other pages be read.
    pub(crate) by: Vec<String>,
    /// Whether that is all there is.
    pub(crate) whole: bool,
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
    Deed { app: app.key.clone(), sites, to: Vec::new(), whats: vec![What::See], button: Button::default() }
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
        let mut by: Vec<String> = Vec::new();
        // The outermost page around a control that isn't allowed, if there is one.
        let mut veil = |place: &Place| {
            if let Some((_, page)) = known.iter().find(|(p, _)| p == place) {
                return page.clone();
            }
            let hidden = place.pages().into_iter().find_map(|page| {
                let ruling = table.rule(&reading(app, &page));
                if ruling.answer == Answer::Allow {
                    ruling.by.iter().for_each(|id| {
                        if !by.contains(id) {
                            by.push(id.clone())
                        }
                    });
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
        hush(&mut view, &withheld, names_pages(app, table));
        let whole = view.controls == seen.controls;
        Told { view, withheld, by, whole }
    }

    /// The page to ask the person for: the one whose website is named, or the window's own if none is.
    pub(crate) fn asks_for(&self, named: Option<&str>) -> Option<Place> {
        let named = named.map(str::trim).filter(|n| !n.is_empty());
        let is = |w: &&Withheld, name: &str| w.place.sites().first().is_some_and(|s| s.to_string() == name);
        let this = named.and_then(|name| self.withheld.iter().find(|w| is(w, name)));
        let own = || self.withheld.iter().find(|w| w.place.pages().len() == 1);
        this.or_else(|| own().filter(|w| w.ruling.answer == Answer::Ask)).map(|w| w.place.clone())
    }

    /// What the agent is told of the pages that it can't see.
    pub(crate) fn notice(&self) -> Option<String> {
        let mut names: [Vec<String>; 2] = Default::default();
        for w in &self.withheld {
            let sites = w.place.sites();
            let name = sites.first().map(ToString::to_string).unwrap_or_default();
            let names = &mut names[usize::from(w.ruling.answer == Answer::Never)];
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let [ask, never] = names.map(|n| n.join(", "));
        let mut all = Vec::new();
        if !ask.is_empty() {
            all.push(format!(
                "Not shown, since the person hasn't allowed it yet: {ask}. To ask them, look with the name as the `filter`."
            ));
        }
        if !never.is_empty() {
            all.push(format!("Not shown, and not allowed: {never}."));
        }
        (!all.is_empty()).then(|| all.join("\n"))
    }
}

/// Takes out what an app itself says of pages: in a browser the names of others, unless every page may be read, and
/// in a window that shows one of those withheld whatever isn't known to be the app's own.
fn hush(view: &mut View, withheld: &[Withheld], names: bool) {
    let mut from = 0;
    // What was looked at before, and what is kept: the names of other pages, and how many answer to a word.
    let mut gone: HashSet<Id> = HashSet::new();
    let mut row: Option<u8> = None;
    while from < view.controls.len() {
        let next = view.controls[from + 1..].iter().position(|c| c.depth == 0);
        let to = next.map_or(view.controls.len(), |n| from + 1 + n);
        let window = &mut view.controls[from..to];
        // What it says is of the page itself, and not of a frame in it.
        let of = |c: &Control| c.place.pages().len() == 1 && withheld.iter().any(|w| w.place == c.place);
        let hidden = !withheld.is_empty() && (window.iter().any(of) || !window.iter().any(Control::in_page));
        let mut tab: Option<(u8, bool)> = None;
        for c in window.iter_mut().filter(|c| !c.in_page()) {
            if c.role == Role::Tab {
                tab = Some((c.depth, c.selected && !hidden));
            } else if tab.is_some_and(|(depth, _)| c.depth <= depth) {
                tab = None;
            }
            let other = !names && tab.is_some_and(|(_, told)| !told);
            row = row.filter(|depth| c.depth > *depth);
            if row.is_none() && !names && matches!(c.role, Role::Row | Role::Option) {
                row = Some(c.depth);
            }
            if row.is_some() {
                gone.insert(c.id);
            }
            // By its whole name: a page can call itself "View" and whatever it likes.
            let own = c.role.writes() || c.role.acts() && c.role != Role::Tab && names::known(&c.label);
            if other || hidden && !own {
                c.label.clear();
            }
            if other || hidden {
                c.value.clear();
                // Whether there is a next match says whether there is one.
                c.disabled = false;
            }
        }
        if hidden {
            view.files.clear();
        }
        from = to;
        row = None;
    }
    view.controls.retain(|c| !gone.contains(&c.id));
}
