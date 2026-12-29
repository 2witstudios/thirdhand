//! What an agent chose in a form counts for whatever commits it, by its kind and also in a later call: "Public", and then
//! an ordinary "Save". A page needn't say that this publishes. What was chosen is seen by the window before a step and
//! after it, however that was done: by a click, a key, or by the page itself because of the step.

use crate::deeds::turns;
use crate::done_on::{places, windows};
use crate::draft::along as shown;
use crate::found::Found;
use crate::guard::{Case, Permit};
use crate::handing::on;
use crate::hands::{Action, App};
use crate::later::{LATER, form, keeps, settles};
use crate::list::distinct;
use crate::names::{Answers, answers, harmless};
use crate::place::{Place, Site};
use crate::price::Prices;
use crate::reach::{Thing, reach};
use crate::risk::{self, Risk, blank, called, quoted, title};
use crate::rules::By;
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
    /// The dialog of a page that it is in.
    pub(crate) dialog: Option<Control>,
    /// If it wasn't asked about where it was chosen: what for.
    pub(crate) waits: Option<Waits>,
}

/// A choice that is asked about with the button that commits it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Waits {
    /// What the page around that warns of.
    says: Vec<String>,
    /// The step of this call that chose it, counted from 1. 0 from an earlier call.
    step: usize,
    /// Whether the person was asked since.
    asked: bool,
}

impl Held {
    /// Whether nobody was ever asked about it.
    fn open(&self) -> bool {
        !self.over && self.waits.as_ref().is_some_and(|w| !w.asked)
    }

    /// It takes the place of this one, which may still wait to be asked about.
    fn after(mut self, was: Option<Held>) -> Held {
        let Some(was) = was.filter(Held::open) else { return self };
        self.waits = self.waits.or(was.waits);
        self.risks.push(Risk::Unclear);
        self.said = if self.said.is_empty() { was.said } else { self.said };
        self
    }

    /// Its dialog, if that is there, maybe drawn anew. Another one without a name can be any.
    fn back(&self, now: &View) -> Option<Control> {
        let d = self.dialog.as_ref()?;
        let open = self.waits.as_ref().is_some_and(|w| !w.asked);
        let mut all = now.controls.iter().filter(|_| open || !blank(&d.label));
        same(d, now).or_else(|| all.find(|c| alike(c, d))).cloned()
    }

    /// What it comes to in this window.
    fn comes_to(&self, view: &View) -> Vec<Risk> {
        match same(&self.c, view) {
            // Whoever set it otherwise since, it is what it is now.
            Some(c) if self.shows && (c.tick, &c.value) != (self.c.tick, &self.c.value) => as_is(c, view),
            // It may be called something else by now, or stand under another heading.
            Some(c) => [self.risks.clone(), kinds(c, view)].concat(),
            None => self.risks.clone(),
        }
    }

    /// What a question says of it that is the first to: with its kinds.
    fn told(&self, view: &View) -> String {
        let kinds: Vec<_> = known(self.comes_to(view)).iter().map(Risk::to_string).collect();
        let said = same(&self.c, view).and_then(shown).unwrap_or_else(|| self.said.clone());
        if kinds.is_empty() { said } else { format!("{said}, which {}", kinds.join(" and ")) }
    }
}

/// All that was chosen in an app, and the last step there with the window before it and what it chooses.
#[derive(Default, Debug)]
pub(crate) struct Choices {
    pub(crate) all: Vec<Held>,
    pub(crate) step: Option<(Action, View, Option<Held>)>,
    /// The pages that keep by themselves what is chosen there.
    kept: Vec<Option<Place>>,
    /// What the question for the last step named, if that step is done.
    asked: Vec<Id>,
}

/// Said of a choice that waits, at the end of the call.
const ONLY_CHOSEN: &str =
    " It is only chosen: no button has saved it yet, and the person wasn't asked about it.";
const KEEPS: &str = " The page may have saved it by itself, and the person wasn't asked about it.";

fn alike(a: &Control, b: &Control) -> bool {
    (a.role, &a.label, &a.place) == (b.role, &b.label, &b.place)
}

/// The same control in this window. A page can use one again for something else.
fn same<'v>(c: &Control, view: &'v View) -> Option<&'v Control> {
    view.get(c.id).filter(|now| alike(now, c))
}

/// The dialog of a page that this is in.
fn dialog(c: &Control, view: &View) -> Option<Control> {
    view.dialog(c.id)?.first().filter(|_| c.in_page()).cloned()
}

/// Whether using it only chooses it. A page can have options that are drawn by themselves, and a row "ja".
fn picks(c: &Control) -> bool {
    chooses(c) || matches!(c.role, Role::Option | Role::Row)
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

/// What this action chooses, for as long as the window doesn't show it. `later`: the step, if it isn't asked about yet.
fn choice(app: &App, action: &Action, view: &View, later: Option<usize>) -> Option<Held> {
    let c = action.control()?.clone();
    let is = |thing: &Thing| match thing {
        Thing::Used(c) => picks(c),
        Thing::Chosen(c) => c.in_page() && c.role == Role::Row,
        Thing::Set(..) | Thing::Picked { .. } | Thing::Command { .. } => true,
        _ => false,
    };
    let found = risk::of(app, action, view, false).filter(|_| reach(app, action, view).iter().any(is))?;
    let waits = later.map(|step| Waits { says: found.says, step, asked: false });
    let mut risks = known(found.risks);
    // From a button's list "Public" is a choice, and "Delete" is done at once.
    risks.retain(|r| c.role != Role::MenuButton || matches!(r, Risk::Publish | Risk::Share));
    risks.extend(waits.as_ref().map(|_| Risk::Unclear));
    let dialog = dialog(&c, view);
    let held = Held { c, said: found.title, risks, shows: false, over: false, dialog, waits };
    (!held.risks.is_empty()).then_some(held)
}

/// Takes these out, and gives one of them, if any one that still waits.
fn take(all: &mut Vec<Held>, which: impl FnMut(&Held) -> bool) -> Option<Held> {
    let (out, left): (Vec<_>, _) = std::mem::take(all).into_iter().partition(which);
    *all = left;
    out.into_iter().max_by_key(Held::open)
}

/// The page something is on, with all its frames.
fn page(place: &Place) -> Option<Place> {
    place.pages().into_iter().next()
}

impl Choices {
    /// A call begins. What has changed since the last, the person did.
    pub(crate) fn begins(&mut self) {
        self.step = None;
        self.all.iter_mut().filter_map(|h| h.waits.as_mut()).for_each(|w| w.step = 0);
    }

    /// Something is about to be done there, in this step. What it chooses counts from now on: nobody may see what comes of it.
    pub(crate) fn acts(&mut self, app: &App, permit: &Permit, view: &View, step: usize) {
        self.asked = permit.asked().to_vec();
        let later = permit.by().contains(&By::here(LATER)).then_some(step);
        let action = permit.action();
        let own = choice(app, action, view, later).map(|own| {
            let was = take(&mut self.all, |h| !h.shows && (h.c.id, &h.said) == (own.c.id, &own.said));
            own.after(was)
        });
        self.all.extend(own.clone());
        self.step = Some((action.clone(), view.clone(), own));
    }

    /// It was done, and so is what its question named. A button that wasn't pressed commits nothing.
    pub(crate) fn done(&mut self) {
        let asked = self.all.iter_mut().filter(|h| self.asked.contains(&h.c.id));
        asked.filter_map(|h| h.waits.as_mut()).for_each(|w| w.asked = true);
    }

    /// What the receipt says of a step whose choice nobody was asked about.
    pub(crate) fn waits(&self, step: usize) -> &'static str {
        let its = |h: &&Held| h.open() && h.waits.as_ref().is_some_and(|w| w.step == step);
        match self.all.iter().find(its) {
            Some(h) if self.kept.contains(&page(&h.c.place)) => KEEPS,
            Some(_) => ONLY_CHOSEN,
            None => "",
        }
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
            if let Some(dialog) = h.back(now) {
                (h.dialog, h.over) = (Some(dialog), false);
            }
        }
        self.kept.extend(now.controls.iter().filter(|c| c.in_page() && keeps(c)).map(|c| page(&c.place)));
        self.kept = distinct(std::mem::take(&mut self.kept));
        let Some((action, before, own)) = &self.step else { return };
        // Whether it can be there all the same: some of its window, or of what the step was about, wasn't read.
        let read = !windows(action, before).iter().any(|window| now.lacks(window));
        let unread = |c: &Control| !read || now.lost(c, before);
        // A choice did more than that if it took away its dialog, or what commits it there.
        let commits = |c: &Control, view| form(c, view).map_or(Vec::new(), |(_, names)| names);
        if let Some(Held { c, waits: Some(_), .. }) = own
            && let left = there(c).first().map_or(Vec::new(), |c| commits(c, now))
            && !(unread(c) || commits(c, before).iter().all(|name| left.contains(name)))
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
            // The page can turn it because of another, and it waits all the same.
            let was = take(&mut self.all, |h| h.c.id == c.id && alike(&h.c, c));
            // An option can say more than the list does once it is chosen.
            let risks = [kinds(c, now), its(c).map_or(Vec::new(), |o| o.risks.clone())].concat();
            let waits = its(c).and_then(|o| o.waits.clone());
            let (c, said, dialog) = (c.clone(), shown(c).unwrap_or_default(), dialog(c, now));
            let held = Held { c, said, risks, shows: true, over: false, dialog, waits }.after(was);
            self.all.extend((!held.risks.is_empty()).then_some(held));
        }
        // Another in its list took the place of one that waits, and waits as that did.
        if let Some(c) = action.control().and_then(|c| same(c, now)).filter(|c| c.selected && c.in_page()) {
            let off =
                |h: &Held| now.list(c.id).iter().any(|o| o.id == h.c.id && o.role == c.role && !o.selected);
            for h in self.all.iter_mut().filter(|h| h.open() && off(h)) {
                (h.c, h.said, h.risks) = (c.clone(), title(c), vec![Risk::Unclear]);
            }
        }
        self.all.retain(|h| h.shows || own.as_ref().is_none_or(|o| (o.c.id, &o.said) != (h.c.id, &h.said)));
        self.all.extend(own.clone().filter(|_| !shows));
        let gone = |c: &Control| same(c, before).is_some() && there(c).is_empty();
        // "Next" goes to another page of the same form.
        let over = |l: &str| (settles(l) || answers(l) == Some(Answers::Refuses)) && !turns(l);
        let reached = reach(app, action, before);
        let left = reached.iter().any(|thing| matches!(thing, Thing::Address(_)));
        let ends = action.control().is_some_and(|c| !picks(c) && over(&c.label) && gone(c));
        // An address can lead nowhere, to a question first, or to another place on the same page.
        let stays = |b: &Control| b.in_page() && now.get(b.id).is_some();
        let other = now.controls.iter().any(Control::in_page) && !before.controls.iter().any(stays);
        // What wasn't read may be there all the same, and so may its dialog.
        let away = |c: &Control| !unread(c) && if left { other } else { ends && gone(c) };
        // With its dialog all is over that was chosen there, on whichever page of it. "Invite" may only bring another.
        let had = |d: &Control| before.get(d.id).is_some();
        let came = now.controls.iter().any(|d| d.role == Role::Dialog && d.in_page() && !had(d));
        let by = action
            .control()
            .filter(|c| !picks(c) && (over(&c.label) || !(came || turns(&c.label) || harmless(&c.label))));
        let closed = by
            .and_then(|c| before.dialog(c.id)?.first())
            .filter(|d| !unread(d) && now.get(d.id).is_none())
            .map(|d| d.id);
        let with =
            |h: &Held| closed.is_some() && h.waits.is_some() && h.dialog.as_ref().map(|d| d.id) == closed;
        // What nobody was asked about ends only with a button that refuses, or when the page is left.
        let refuses =
            |thing: &Thing| matches!(thing, Thing::Used(c) if answers(&c.label) == Some(Answers::Refuses));
        let refused = reached.iter().any(refuses);
        let ended = |h: &Held| (away(&h.c) || with(h)) && (left || refused || !h.open());
        self.all.iter_mut().filter(|h| ended(h)).for_each(|h| h.over = true);
        let few = self.all.len() < 200;
        self.all.retain(|h| few || !h.over);
    }
}

/// What counts for a step: all that is on the same page, or on one that can't be told. A form can have its button outside
/// of its frame. For a file that is what nobody was asked about, on the page that gets it.
fn counted<'a>(case: &Case<'a>, found: Option<&Found>) -> impl Iterator<Item = &'a Held> {
    let files = found.is_some_and(Found::gives_files);
    let here = on(found, places(&case.app, &case.action, case.view));
    let here: Vec<_> = here.iter().map(page).collect();
    // The window for files can be any page's.
    let any = found.and_then(|f| f.given.as_ref()).is_some_and(|given| given.page.is_none());
    let untold = |page: &Option<Place>| page.as_ref().is_some_and(|p| p.sites().contains(&&Site::Untold));
    let there = move |h: &Held| {
        let page = page(&h.c.place);
        let maybe = page.is_some() && (any || untold(&page) || here.iter().any(untold));
        h.risks.is_empty() || maybe || here.contains(&page)
    };
    case.gone.iter().filter(move |h| !h.over && (!files || h.open()) && there(h))
}

/// What of it the window no longer shows.
pub(crate) fn unseen<'a>(case: &Case<'a>) -> impl Iterator<Item = &'a Held> {
    counted(case, None).filter(|h| same(&h.c, case.view).is_none())
}

/// What a step comes to with all that it commits. No yes to that lasts: next time something else is chosen.
pub(crate) fn along(case: &Case<'_>, mut found: Option<Found>) -> Option<Found> {
    let Case { app, action, view, .. } = case;
    let all: Vec<&Held> = counted(case, found.as_ref()).collect();
    let more: Vec<Risk> = all.iter().flat_map(|h| h.comes_to(view)).collect();
    if more.is_empty() || !commits_it(app, action, view, found.as_ref()) {
        if let Some(all) = found.as_mut().and_then(|f| f.habit.as_mut()?.exactly.as_mut()) {
            all.extend(distinct(unseen(case).map(|h| format!("out of sight {}", h.said))));
        }
        return found;
    }
    let found = found.unwrap_or_else(|| Found { title: called(action), ..Found::default() });
    let risks = Found::all([&found.risks[..], &more].concat(), String::new())?.risks;
    let open: Vec<&Held> = all.into_iter().filter(|h| h.open()).collect();
    let warns = open.iter().filter_map(|h| h.waits.as_ref()).flat_map(|w| w.says.iter().cloned());
    Some(Found {
        risks,
        habit: None,
        // A sum in the path of a file is none.
        sale: found.gives_files(),
        says: distinct(found.says.into_iter().chain(warns)),
        open: open.iter().map(|h| (h.c.id, h.told(view))).collect(),
        ..found
    })
}

/// Whether a step commits what is chosen: a button, an item or a key that isn't known to do no harm, or is called by it. Not
/// what only goes somewhere, refuses, or chooses more.
fn commits_it(app: &App, action: &Action, view: &View, found: Option<&Found>) -> bool {
    // A page can have a file at once, and so all that was chosen for it. Only what nobody was asked about counts here.
    if found.is_some_and(|f| f.given.is_some()) {
        return true;
    }
    let harms = found.is_some_and(|f| f.risks.iter().any(|r| !matches!(r, Risk::Go | Risk::Unread)));
    // A double click or Return on one of a list can choose it and be the end of its dialog.
    let ends = matches!(action, Action::Open(_)) || matches!(action, Action::Keys(k, _) if k.key == "return");
    reach(app, action, view).iter().any(|thing| match thing {
        Thing::Used(c) | Thing::Chosen(c) | Thing::Picked { option: c, .. } if picks(c) => {
            ends && c.in_page()
        }
        Thing::Used(c) => answers(&c.label) != Some(Answers::Refuses) && (harms || settles(&c.label)),
        Thing::Item(path) => harms || saves(path),
        Thing::Sent(..) | Thing::Hidden(_) => true,
        // Save with a list beside it, and Save on one.
        Thing::Chosen(c) if c.role.unfolds() => settles(&c.label) || harms && !harmless(&c.label),
        // A tab can be called "Save".
        Thing::Chosen(c) => settles(&c.label),
        Thing::Opened(c) => harms && c.in_page(),
        Thing::Command { of, option } => harms || settles(&of.label) || settles(&option.label),
        Thing::OneOf(all, _) => all.iter().any(|c| c.role == Role::Option && settles(&c.label)),
        Thing::Dark(_) => harms,
        _ => false,
    })
}
