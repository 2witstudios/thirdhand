//! What an agent chose in a form counts for whatever commits it, by its kind and also in a later call: "Public", and then
//! an ordinary "Save". A page needn't say that this publishes.

use crate::deeds::turns;
use crate::done_on::places;
use crate::found::Found;
use crate::guard::Case;
use crate::hands::{Action, App};
use crate::known::SAVES;
use crate::list::distinct;
use crate::names::{Answers, answers, commits};
use crate::place::Place;
use crate::price::Prices;
use crate::reach::{Thing, reach};
use crate::risk::{self, Risk, called};
use crate::saving::saves;
use crate::set::{about, does};
use crate::using::chooses;
use crate::view::{Control, Id, Role, Tick, View};

/// One thing that was set before a step.
#[derive(Clone, Hash, Debug)]
pub struct Held {
    id: Id,
    place: Place,
    /// The dialog it is in.
    dialog: Option<Id>,
    /// What was done, or what is in it now.
    said: String,
    /// What it is known to come to, whichever way it was turned.
    risks: Vec<Risk>,
}

fn dialog(c: &Control, view: &View) -> Option<Id> {
    view.dialog(c.id).and_then(|all| all.first()).map(|c| c.id)
}

impl Held {
    /// What was filled in and is out of sight. Its kind was that of a text.
    pub(crate) fn text(c: &Control, said: String) -> Held {
        Held { id: c.id, place: c.place.clone(), dialog: None, said, risks: Vec::new() }
    }

    /// What this action chooses, if anything.
    pub(crate) fn chosen(app: &App, action: &Action, view: &View) -> Option<Held> {
        let c = reach(app, action, view).into_iter().find_map(|thing| match thing {
            Thing::Used(c) if chooses(&c) => Some(c),
            Thing::Chosen(c) if chooses(&c) || c.in_page() && matches!(c.role, Role::Row | Role::Option) => {
                Some(c)
            }
            Thing::Set(c, _) | Thing::Picked { of: c, .. } => Some(c),
            _ => None,
        })?;
        let found = risk::of(app, action, view, false);
        let (said, mut risks) = found.map_or_else(|| (called(action), Vec::new()), |f| (f.title, f.risks));
        // "On" says nothing by itself, and what stands above it does.
        if let Some(at) = view.controls.iter().position(|o| o.id == c.id && c.role == Role::Radio) {
            let on = Control { tick: Some(Tick::On), ..c.clone() };
            risks.extend(does(&on, about(&view.controls, at), &Prices::of(view, &[], &c, false)));
        }
        risks.retain(|r| *r < Risk::Open);
        Some(Held { id: c.id, dialog: dialog(&c, view), place: c.place, said, risks: distinct(risks) })
    }
}

/// Keeps what is about to be chosen, instead of what was chosen there before.
pub(crate) fn hold(all: &mut Vec<Held>, one: Option<Held>) {
    if let Some(one) = one {
        all.retain(|h| h.id != one.id);
        all.extend(Some(one).filter(|h| !h.risks.is_empty()));
    }
}

/// After a step: what it took back by choosing another, and what is done with now that the form has gone with its button.
/// What it is on a page before this one, or behind something that was asked on the way, still counts.
pub(crate) fn settle(all: &mut Vec<Held>, app: &App, action: &Action, before: &View, now: &View) {
    if let Some(chosen) = Held::chosen(app, action, before) {
        let off =
            |h: &Held| now.get(h.id).is_some_and(|c| c.role == Role::Radio && c.tick == Some(Tick::Off));
        all.retain(|h| h.id == chosen.id || !off(h));
    }
    let Some(c) = action.control().filter(|c| now.get(c.id).is_none() && !now.partial()) else { return };
    if action.commits() && (commits(&c.label) || SAVES.names(&c.label)) && !turns(&c.label) {
        let its = |h: &Held| h.place == c.place && h.dialog == dialog(c, before);
        all.retain(|h| !its(h) || now.get(h.id).is_some());
    }
}

/// What was set there and the window no longer shows, as a question says it.
pub(crate) fn unseen<'a>(case: &Case<'a>) -> Vec<&'a str> {
    let here = places(&case.app, &case.action, case.view);
    let there = |h: &&Held| h.risks.is_empty() || here.contains(&h.place);
    distinct(
        case.gone.iter().filter(there).filter(|h| case.view.get(h.id).is_none()).map(|h| h.said.as_str()),
    )
}

/// What a step comes to with all that it commits. No yes to that lasts: next time something else is chosen.
pub(crate) fn along(case: &Case<'_>, mut found: Option<Found>) -> Option<Found> {
    let Case { app, action, view, gone, .. } = case;
    let here = places(app, action, view);
    let its = gone.iter().filter(|h| here.contains(&h.place));
    let more: Vec<Risk> = its.flat_map(|h| h.risks.iter().copied()).collect();
    if more.is_empty() || !commits_it(app, action, view, found.as_ref()) {
        let around = found.as_mut().and_then(|f| f.habit.as_mut()?.exactly.as_mut());
        around
            .into_iter()
            .for_each(|all| all.extend(unseen(case).iter().map(|one| format!("out of sight {one}"))));
        return found;
    }
    let found = found.unwrap_or_else(|| Found { title: called(action), ..Found::default() });
    let all = Found::all([found.risks, more].concat(), found.title)?;
    Some(Found { says: found.says, to: found.to, ..all })
}

/// Whether a step commits what is chosen: anything that isn't known to do no harm, and what is called by it. Not what only
/// goes somewhere, refuses, or chooses more.
fn commits_it(app: &App, action: &Action, view: &View, found: Option<&Found>) -> bool {
    let harms = found.is_some_and(|f| f.risks.iter().any(|r| !matches!(r, Risk::Go | Risk::Unread)));
    let named = |l: &str| commits(l) || turns(l) || SAVES.names(l);
    let is = |thing: &Thing| match thing {
        Thing::Used(c) => answers(&c.label) != Some(Answers::Refuses) && (harms || named(&c.label)),
        Thing::Item(path) => harms || saves(path),
        Thing::Sent(..) | Thing::Hidden(_) => true,
        Thing::Chosen(_) | Thing::Written(_) | Thing::Removed(_) => false,
        _ => harms,
    };
    Held::chosen(app, action, view).is_none() && reach(app, action, view).iter().any(is)
}
