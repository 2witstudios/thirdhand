//! What an agent may hear of a window. Of a website that isn't allowed it is the name and nothing else: not what is on
//! the page, nor what a browser says of it in a title, a tab or its address field.
//!
//! The person is asked by the whole window. Whatever an agent reads is made from [`Told`].

use std::ops::Deref;

use crate::hands::{App, Kind};
use crate::place::{Place, Site};
use crate::rules::{Answer, What};
use crate::table::{Button, Deed, Ruling, Table, sites};
use crate::view::{Control, Role, View};
use crate::watch::Seen;

/// A window without what the agent may not hear of it.
#[derive(Clone, Debug)]
pub(crate) struct Told {
    view: View,
    /// The websites that are there by name only, and what the rules say of them. The page of the window in use first.
    pub(crate) withheld: Vec<Withheld>,
    /// The rules that let the other pages be read.
    pub(crate) by: Vec<String>,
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
    Deed { app: app.key.clone(), sites: sites(app, place), whats: vec![What::See], button: Button::default() }
}

/// Whether a browser may say what a page is called without saying whose it is.
pub(crate) fn names_pages(app: &App, table: &Table) -> bool {
    let unknown = Deed { sites: vec![Site::Untold], ..reading(app, &Place::App) };
    app.kind != Kind::Browser || table.rule(&unknown).answer == Answer::Allow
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
        let mut view = View { controls, ..View::clone(seen) };
        if app.kind == Kind::Browser {
            hush(&mut view, &withheld, names_pages(app, table));
        }
        Told { view, withheld, by }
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

/// Takes out what a browser itself says of pages: tabs always, unless every page may be read, and the rest in a
/// window that shows one of those withheld.
fn hush(view: &mut View, withheld: &[Withheld], names: bool) {
    let mut from = 0;
    while from < view.controls.len() {
        let next = view.controls[from + 1..].iter().position(|c| c.depth == 0);
        let to = next.map_or(view.controls.len(), |n| from + 1 + n);
        let window = &mut view.controls[from..to];
        let hidden = window.iter().any(|c| withheld.iter().any(|w| w.place == c.place));
        let mut tab: Option<(u8, bool)> = None;
        for c in window.iter_mut().filter(|c| !c.in_page()) {
            if c.role == Role::Tab {
                tab = Some((c.depth, c.selected && !hidden));
            } else if tab.is_some_and(|(depth, _)| c.depth <= depth) {
                tab = None;
            }
            let other = !names && tab.is_some_and(|(_, told)| !told);
            // What was looked at before, and what is kept: the names of other pages.
            let listed = !names && matches!(c.role, Role::Row | Role::Option);
            if other
                || listed
                || hidden && matches!(c.role, Role::Window | Role::Dialog | Role::Text | Role::Tab)
            {
                c.label.clear();
            }
            if other || listed || hidden {
                c.value.clear();
            }
        }
        if hidden {
            view.files.clear();
        }
        from = to;
    }
}
