//! What an agent chose in a form counts for whatever commits it, by its kind and also in a later call: "Public", and then
//! an ordinary "Save". A page needn't say that this publishes. What was chosen is seen by the window before a step and
//! after it, however that was done: by a click, a key, or by the page itself because of the step.

use crate::deeds::turns;
use crate::done_on::places;
use crate::draft::along as shown;
use crate::found::Found;
use crate::guard::Case;
use crate::hands::{Action, App};
use crate::later::{form, keeps, later, settles};
use crate::list::distinct;
use crate::names::{Answers, answers, harmless};
use crate::place::Place;
use crate::price::Prices;
use crate::reach::{Thing, reach};
use crate::risk::{self, Risk, called, quoted};
use crate::saving::saves;
use crate::set::{about, does};
use crate::using::chooses;
use crate::view::{Control, Id, Role, Tick, View};

/// One thing that was set before a step.
#[derive(Clone, PartialEq, Debug)]
pub struct Held {
    /// The control as it was left.
    pub(crate) c: Control,
    /// What a question says of it.
    pub(crate) said: String,
    /// What it is known to come to, whichever way it was turned.
    pub(crate) risks: Vec<Risk>,
    /// Whether the control shows that it was chosen.
    pub(crate) shows: bool,
    /// Its form is gone. It counts again if it comes back.
    pub(crate) over: bool,
    /// The dialog it was chosen in, if it wasn't asked about.
    pub(crate) form: Option<Id>,
}

/// All that was chosen in an app, and the last step there with the window before it and what it chooses.
#[derive(Default, Debug)]
pub(crate) struct Choices {
    pub(crate) all: Vec<Held>,
    pub(crate) step: Option<(Action, View, Option<Held>)>,
    /// The pages that keep by themselves what is chosen there.
    kept: Vec<Option<Place>>,
}

fn alike(a: &Control, b: &Control) -> bool {
    (a.role, &a.label, &a.place) == (b.role, &b.label, &b.place)
}

/// The same control in this window. A page can use one again for something else.
fn same<'v>(c: &Control, view: &'v View) -> Option<&'v Control> {
    view.get(c.id).filter(|now| alike(now, c))
}

/// Whether using it only chooses it. A page can have options that are drawn by themselves.
fn picks(c: &Control) -> bool {
    chooses(c) || c.role == Role::Option
}

fn known(mut risks: Vec<Risk>) -> Vec<Risk> {
    risks.retain(|r| *r < Risk::Open);
    distinct(risks)
}

/// What it comes to that this is set as it is.
fn as_is(c: &Control, view: &View) -> Vec<Risk> {
    let at = view.controls.iter().position(|o| o.id == c.id);
    known(does(c, at.and_then(|at| about(&view.controls, at)), &Prices::of(view, &[], c, false)))
}

/// The same, or that it was set until now: nobody turns off a radio button by itself.
fn kinds(c: &Control, view: &View) -> Vec<Risk> {
    let tick = if c.role == Role::Radio { c.tick } else { c.tick.map(|_| Tick::On) };
    as_is(&Control { tick, ..c.clone() }, view)
}

/// What this action chooses, for as long as the window doesn't show it. `kept`: the page keeps that by itself.
fn choice(app: &App, action: &Action, view: &View, kept: bool) -> Option<Held> {
    let c = action.control()?.clone();
    let is = |thing: &Thing| match thing {
        Thing::Used(c) => picks(c),
        Thing::Chosen(c) => c.in_page() && c.role == Role::Row,
        Thing::Set(..) | Thing::Picked { .. } | Thing::Command { .. } => true,
        _ => false,
    };
    let found = risk::of(app, action, view, false).filter(|_| reach(app, action, view).iter().any(is))?;
    let form =
        form(&c, view).filter(|_| !kept && later(app, action, view, &found)).map(|(dialog, _)| dialog.id);
    let mut risks = known(found.risks);
    // From a button's list "Public" is a choice, and "Delete" is done at once.
    risks.retain(|r| c.role != Role::MenuButton || matches!(r, Risk::Publish | Risk::Share));
    risks.extend(form.map(|_| Risk::Unclear));
    (!risks.is_empty()).then_some(Held { c, said: found.title, risks, shows: false, over: false, form })
}

/// The page something is on, with all its frames.
fn page(place: &Place) -> Option<Place> {
    place.pages().into_iter().next()
}

impl Choices {
    /// Something is about to be done there.
    pub(crate) fn acts(&mut self, app: &App, action: &Action, view: &View) {
        let kept = self.keeps(action);
        self.step = Some((action.clone(), view.clone(), choice(app, action, view, kept)));
    }

    /// Whether the page that this is done on keeps by itself what is chosen there, by all that was seen of it.
    pub(crate) fn keeps(&self, action: &Action) -> bool {
        action.control().is_some_and(|c| self.kept.contains(&page(&c.place)))
    }

    /// The window was read again. What differs from before the last step came of that.
    pub(crate) fn notice(&mut self, app: &App, now: &View) {
        let there = |c: &Control| now.controls.iter().filter(|o| alike(o, c)).collect::<Vec<_>>();
        for h in &mut self.all {
            // Drawn anew, or back again.
            if let [c] = there(&h.c)[..]
                && (c.tick, &c.value) == (h.c.tick, &h.c.value)
            {
                (h.c.id, h.over) = (c.id, false);
            }
        }
        self.kept.extend(now.controls.iter().filter(|c| c.in_page() && keeps(c)).map(|c| page(&c.place)));
        self.kept = distinct(std::mem::take(&mut self.kept));
        let Some((action, before, own)) = &self.step else { return };
        // A choice did more than that if it took away its dialog, or what commits it there.
        let commits = |c: &Control, view| form(c, view).map_or(Vec::new(), |(_, names)| names);
        if let Some(Held { c, form: Some(_), .. }) = own
            && let left = there(c).first().map_or(Vec::new(), |c| commits(c, now))
            && !(now.partial() || commits(c, before).iter().all(|name| left.contains(name)))
        {
            self.kept.push(page(&c.place));
        }
        let sets = |c: &Control| chooses(c) || c.role.unfolds() || c.role == Role::Combo || c.role.counts();
        let turned = |c: &Control| same(c, before).is_some_and(|b| (b.tick, &b.value) != (c.tick, &c.value));
        // It changed itself, or shows now what was picked elsewhere.
        let its = |c: &Control| own.as_ref().filter(|o| o.c.id == c.id || o.said.contains(&quoted(&c.value)));
        let mut shows = own.is_none();
        for c in now.controls.iter().filter(|c| sets(c) && turned(c)) {
            shows |= its(c).is_some();
            self.all.retain(|h| h.c.id != c.id || !alike(&h.c, c));
            // An option can say more than the list does once it is chosen.
            let risks = distinct([kinds(c, now), its(c).map_or(Vec::new(), |o| o.risks.clone())].concat());
            if !risks.is_empty() {
                let said = shown(c).unwrap_or_default();
                let form = its(c).and_then(|o| o.form);
                self.all.push(Held { c: c.clone(), said, risks, shows: true, over: false, form });
            }
        }
        self.all.retain(|h| h.shows || own.as_ref().is_none_or(|o| (o.c.id, &o.said) != (h.c.id, &h.said)));
        self.all.extend(own.clone().filter(|_| !shows));
        let gone = |c: &Control| same(c, before).is_some() && there(c).is_empty();
        // "Next" goes to another page of the same form.
        let over = |l: &str| (settles(l) || answers(l) == Some(Answers::Refuses)) && !turns(l);
        let left = reach(app, action, before).iter().any(|thing| matches!(thing, Thing::Address(_)));
        let ends = action.control().is_some_and(|c| over(&c.label) && gone(c));
        // An address can lead nowhere, to a question first, or to another place on the same page.
        let stays = |b: &Control| b.in_page() && now.get(b.id).is_some();
        let other = now.controls.iter().any(Control::in_page) && !before.controls.iter().any(stays);
        let away = |c: &Control| if left { other } else { ends && gone(c) };
        // With its dialog all is over that was chosen there, on whichever page of it.
        let by = action.control().filter(|c| !picks(c) && (over(&c.label) || !harmless(&c.label)));
        let closed =
            by.and_then(|c| before.dialog(c.id)?.first()).map(|d| d.id).filter(|d| now.get(*d).is_none());
        let with = |h: &Held| closed.is_some() && h.form == closed;
        self.all.iter_mut().filter(|h| away(&h.c) || with(h)).for_each(|h| h.over = true);
        let few = self.all.len() < 200;
        self.all.retain(|h| few || !h.over);
    }
}

/// What counts for a step: all that is on the same page. A form can have its button outside of its frame.
fn counted<'a>(case: &Case<'a>) -> impl Iterator<Item = &'a Held> {
    let here: Vec<_> = places(&case.app, &case.action, case.view).iter().map(page).collect();
    case.gone.iter().filter(move |h| !h.over && (h.risks.is_empty() || here.contains(&page(&h.c.place))))
}

/// What of it the window no longer shows, as a question says it.
pub(crate) fn unseen<'a>(case: &Case<'a>) -> Vec<&'a str> {
    distinct(counted(case).filter(|h| same(&h.c, case.view).is_none()).map(|h| h.said.as_str()))
}

/// What a step comes to with all that it commits. No yes to that lasts: next time something else is chosen.
pub(crate) fn along(case: &Case<'_>, mut found: Option<Found>) -> Option<Found> {
    let Case { app, action, view, .. } = case;
    let more: Vec<Risk> = counted(case)
        .flat_map(|h| match same(&h.c, view) {
            // Whoever set it otherwise since, it is what it is now.
            Some(c) if h.shows && (c.tick, &c.value) != (h.c.tick, &h.c.value) => as_is(c, view),
            // It may be called something else by now, or stand under another heading.
            Some(c) => [h.risks.clone(), kinds(c, view)].concat(),
            None => h.risks.clone(),
        })
        .collect();
    if more.is_empty() || !commits_it(app, action, view, found.as_ref()) {
        if let Some(all) = found.as_mut().and_then(|f| f.habit.as_mut()?.exactly.as_mut()) {
            all.extend(unseen(case).iter().map(|one| format!("out of sight {one}")));
        }
        return found;
    }
    let found = found.unwrap_or_else(|| Found { title: called(action), ..Found::default() });
    let all = Found::all([&found.risks[..], &more].concat(), found.title.clone())?;
    Some(Found { risks: all.risks, habit: None, sale: false, ..found })
}

/// Whether a step commits what is chosen: a button, an item or a key that isn't known to do no harm, or is called by it. Not
/// what only goes somewhere, refuses, or chooses more.
fn commits_it(app: &App, action: &Action, view: &View, found: Option<&Found>) -> bool {
    // A file is only given to the form. The question for it says all there is to say, and none of what was chosen.
    if found.is_some_and(|f| f.given.as_ref().is_some_and(|given| given.files.is_some())) {
        return false;
    }
    let harms = found.is_some_and(|f| f.risks.iter().any(|r| !matches!(r, Risk::Go | Risk::Unread)));
    reach(app, action, view).iter().any(|thing| match thing {
        Thing::Used(c) if picks(c) => false,
        Thing::Used(c) => answers(&c.label) != Some(Answers::Refuses) && (harms || settles(&c.label)),
        Thing::Item(path) => harms || saves(path),
        Thing::Sent(..) | Thing::Hidden(_) => true,
        // Save with a list beside it, and Save on one.
        Thing::Chosen(c) if c.role.unfolds() => settles(&c.label) || harms && !harmless(&c.label),
        Thing::Command { of, option } => harms || settles(&of.label) || settles(&option.label),
        Thing::OneOf(all, _) => all.iter().any(|c| c.role == Role::Option && settles(&c.label)),
        Thing::Dark(_) => harms,
        _ => false,
    })
}
