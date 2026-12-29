//! What it comes to when a button is used, or a command is chosen from one.

use crate::choosing::at_once;
use crate::close;
use crate::deeds::acts;
use crate::draft::{SMALL, nameless, other};
use crate::found::Found;
use crate::habit::{Habit, habit};
use crate::hands::{self, App};
use crate::known::{CREATES, SAVES, SAVES_CHANGES};
use crate::money::amounts;
use crate::names::{self, Answers, answers};
use crate::place::Site;
use crate::price::Prices;
use crate::reach::MANY;
use crate::risk::{Risk, blank, legible, opens, title, told};
use crate::saving::saves_more;
use crate::says::{agreed, asked_beside, asked_of, refused, risks, said_around, scope, sentence};
use crate::sentences::unsaved;
use crate::set::{about, does, idle, in_dialogs, in_list, sets, writes_only};
use crate::view::{Control, Role, View};

/// Whether using it chooses it, or turns it on or off.
pub(crate) fn chooses(c: &Control) -> bool {
    matches!(c.role, Role::Checkbox | Role::Radio | Role::Switch)
}

/// Whether anything about it can be remembered. On a website only if it can be told
/// whose it is.
pub(crate) fn kept(c: &Control) -> bool {
    c.place.sites().iter().all(|site| matches!(site, Site::Host(_)))
}

/// Whether it is on a page and called by what keeps something there, whatever sort of thing it is and however it is used.
pub(crate) fn keeps(c: &Control) -> bool {
    let named = |l: &str| [&SAVES, &SAVES_CHANGES, &CREATES].iter().any(|list| list.names(l));
    c.in_page() && (named(&c.label) || named(&c.value))
}

/// What it comes to that one of these is used, whichever: all that each of them does. Where they are too many to go
/// through each with its window, whatever their names and the window speak of.
pub(crate) fn any_of(app: &App, all: &[Control], view: &View) -> Vec<Found> {
    let mut each: Vec<&Control> = Vec::new();
    for c in all {
        if each.len() <= MANY && !each.iter().any(|e| (&e.label, &e.value) == (&c.label, &c.value)) {
            each.push(c);
        }
    }
    if each.len() <= MANY && all.iter().all(|c| c.role == Role::Button) {
        return each.into_iter().filter_map(|c| used(app, c, view)).collect();
    }
    let Some(one) = all.first() else { return Vec::new() };
    let texts = said_around(app, scope(app, view, Some(one)), one, true);
    let names = all.iter().flat_map(|c| names::risks(&c.label).into_iter().chain(names::risks(&c.value)));
    let mut found: Vec<Risk> = names.chain(texts.iter().flat_map(|t| risks(t))).collect();
    found.push(Risk::Unclear);
    found.extend(all.iter().any(keeps).then_some(Risk::Keep));
    let read = |c: &Control| legible(c) && !close::unread(view, &view.controls, c);
    found.extend((!all.iter().all(read)).then_some(Risk::Unread));
    Found::all(found, String::new()).into_iter().collect()
}

/// A control that does something when it is used. It runs if its name is known.
pub(crate) fn used(app: &App, c: &Control, view: &View) -> Option<Found> {
    used_in(app, c, view, scope(app, view, Some(c)))
}

/// The same for one that may be a command of the window without a button there: File > Save. Every one of [`SOURCES`] is
/// asked for what it knows, and none of them knows of another. All that they find counts.
pub(crate) fn used_in(app: &App, c: &Control, view: &View, around: &[Control]) -> Option<Found> {
    let step = Step::of(app, c, view, around);
    let mut all = Fact::default();
    for (_, find) in SOURCES.iter().filter(|(leaves_out, _)| !leaves_out(step.kind)) {
        let fact = find(&step);
        all.risks.extend(fact.risks);
        all.says.extend(fact.says);
        all.to.extend(fact.to);
    }
    let only_goes = !all.to.is_empty() && all.risks.iter().all(|r| matches!(r, Risk::Go | Risk::Unread));
    let title = match &all.to[..] {
        [site] if only_goes => format!("open and use {site} with the link {}", title(c)),
        _ => title(c),
    };
    let mut found = Found::all(all.risks, title)?;
    // "Yes" in a window that says nothing would be a yes to any other of that kind.
    let shown = !(view.lacks(around) || step.more || names::agrees(&c.label) && all.says.is_empty());
    if !only_goes && kept(c) && shown && !at_once(&step.texts) && told(&c.label) {
        let what = vec![c.role.word().to_owned(), c.label.clone()];
        // Whatever is filled in for a button that isn't known is what it makes.
        let makes = step.kind == Kind::Makes && around.iter().any(|o| o.id != c.id && sets(o));
        found.habit = habit(app, view, around, Some(c.id), what).map(|h| Habit { makes, ..h });
    }
    found.says = all.says.into_iter().map(str::to_owned).collect();
    (found.to, found.sale) = (all.to, step.topic);
    Some(found)
}

/// What a control is, as far as its name and the question beside it say.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// "OK", "Yes", "Continue": it agrees to whatever its window says.
    Agrees,
    /// "Create", or any other name in a dialog that isn't known: it agrees to that as well, and is asked about whatever
    /// that is.
    Makes,
    /// "Apply", or "Save" in a dialog: it keeps what the dialog says and what is set there.
    Keeps,
    /// "Cancel".
    Refuses,
    /// It saves the open document, and that is all.
    Saves,
    /// Its whole name is known to do no harm, and nothing there says otherwise.
    Known,
    /// A link to its own website, or a tab, with a name that does nothing: it is only looked at.
    Looks,
    /// Anything else.
    Does,
}

/// What one of them found.
#[derive(Default)]
struct Fact<'v> {
    risks: Vec<Risk>,
    /// What the window says of it.
    says: Vec<&'v str>,
    /// Where it leads.
    to: Vec<Site>,
}

type Leaves = fn(Kind) -> bool;
type Finds = for<'s, 'v> fn(&'s Step<'v>) -> Fact<'v>;

/// All that know a part of what a step comes to, each with the kinds of step it is left out of, and why. Nothing else
/// ever is, and where a step leads is always told.
const SOURCES: [(Leaves, Finds); 11] = [
    // What a topic speaks of is only read.
    (|k| k == Kind::Looks, |s| Fact::from(s.named.clone())),
    (|k| !matches!(k, Kind::Agrees | Kind::Makes | Kind::Keeps), |s| s.agreed()),
    (|k| !matches!(k, Kind::Agrees | Kind::Makes), |s| s.filled()),
    (Kind::is_harmless, |s| s.chosen()),
    // Icons without a name are everywhere, and none of them changes what "Copy" or "Cancel" does.
    (Kind::is_harmless, |s| s.picture()),
    (|k| k != Kind::Refuses, |s| s.refused()),
    (|k| k != Kind::Saves, |s| s.saved()),
    // What its window says of an answer is all told by what it agrees to, or refuses.
    (|k| !matches!(k, Kind::Makes | Kind::Does), |s| s.warnings()),
    // Whatever wasn't read can be the question, or a warning. In a dialog nothing is one of these two then; no long page
    // is ever read whole.
    (|k| matches!(k, Kind::Known | Kind::Looks), |s| Fact::from(s.unread())),
    (|k| !matches!(k, Kind::Makes | Kind::Keeps | Kind::Does), |s| s.unknown()),
    (|_| false, |s| s.address()),
];

impl Kind {
    /// Whether it does nothing of its own there.
    fn is_harmless(self) -> bool {
        matches!(self, Kind::Refuses | Kind::Saves | Kind::Known | Kind::Looks)
    }
}

impl<R: IntoIterator<Item = Risk>> From<R> for Fact<'_> {
    fn from(risks: R) -> Self {
        Fact { risks: risks.into_iter().collect(), ..Fact::default() }
    }
}

/// A control in its window, and what stands there. Nothing here is judged yet.
struct Step<'v> {
    app: &'v App,
    c: &'v Control,
    view: &'v View,
    around: &'v [Control],
    kind: Kind,
    /// Whether its name only says what a link or a tab is about.
    topic: bool,
    /// What its name says that it does, and what else stands on it. Nothing if no word there is known.
    named: Vec<Risk>,
    /// Whether it is in a dialog that wasn't read whole.
    unsure: bool,
    /// Whether it says something beside its name.
    more: bool,
    /// Whether it is in a dialog, or in a window that is about one thing.
    dialog: bool,
    small: bool,
    /// What the window says. What a list holds is no warning: a price in a row is what is for sale.
    texts: Vec<&'v str>,
    prices: Prices<'v>,
}

impl<'v> Step<'v> {
    fn of(app: &'v App, c: &'v Control, view: &'v View, around: &'v [Control]) -> Step<'v> {
        let value = c.value.trim();
        let answer = answers(&c.label);
        let agrees = answer == Some(Answers::Agrees) || names::agrees(&c.label);
        let leads = matches!(c.role, Role::Link | Role::Tab | Role::Disclosure);
        let topic = leads && !blank(&c.label) && !acts(&c.label) && !asked_beside(around, c, view);
        let mut step = Step {
            app,
            c,
            view,
            around,
            kind: Kind::Does,
            topic,
            named: Vec::new(),
            unsure: false,
            more: !value.is_empty() && value != c.label && c.tick.is_none(),
            dialog: around.first().is_some_and(|w| w.role == Role::Dialog),
            small: around.len() <= SMALL,
            texts: said_around(app, around, c, false),
            prices: Prices::of(view, around, c, agrees || names::commits(&c.label)),
        };
        step.unsure = (step.dialog || view.dialog(c.id).is_some()) && step.partly();
        // A sum is what something costs that is for sale here, and elsewhere what the link comes to.
        let sum = |t: &str| !amounts(t).is_empty();
        let sold = c.role != Role::Link || c.stays() || !(sum(&c.label) || sum(&c.value));
        step.topic &= !step.unsure && sold;
        step.named = step.name();
        step.named.extend(names::risks(if step.more { value } else { "" }));
        step.kind = match answer {
            _ if step.topic && (c.role != Role::Link || c.website().is_some()) => Kind::Looks,
            _ if agrees => Kind::Agrees,
            Some(_) => Kind::Refuses,
            None if SAVES.names(&c.label) && !step.more && !saves_more(app, around, Some(c)) => Kind::Saves,
            None if step.is_known() => Kind::Known,
            None if view.dialog(c.id).is_none() || !step.named.is_empty() => Kind::Does,
            None if names::commits(&c.label) => Kind::Keeps,
            None => Kind::Makes,
        };
        step
    }

    /// A known name counts in a window that says nothing against it. In a large one only a sentence does.
    fn is_known(&self) -> bool {
        let name = &self.c.label;
        // A list that is shown is a button too: in a page, or where it has a first thing to do.
        let lists = self.c.role == Role::MenuButton && names::views(name);
        let place = self.c.role == Role::Link && names::place(name);
        let against = |t: &&str| self.warns(t) && (self.small || sentence(t));
        self.named.is_empty()
            && !self.more
            && !self.unsure
            && (place || lists || names::harmless(name))
            && !self.texts.iter().any(against)
            && !at_once(&self.sentences())
    }

    fn sentences(&self) -> Vec<&'v str> {
        self.texts.iter().copied().filter(|t| sentence(t)).collect()
    }

    fn warns(&self, text: &str) -> bool {
        self.prices.cost(text) || sentence(text) && !risks(text).is_empty()
    }

    /// Where a link leads, unless it stays on its own website.
    fn address(&self) -> Fact<'v> {
        let to = self.c.website().into_iter().filter(|_| self.c.role == Role::Link && !self.c.stays());
        let to: Vec<Site> = to.cloned().collect();
        let unread = to.contains(&Site::Untold).then_some(Risk::Unread);
        Fact { risks: to.iter().map(|_| Risk::Go).chain(unread).collect(), to, ..Fact::default() }
    }

    fn name(&self) -> Vec<Risk> {
        let label = &self.c.label;
        let mut found = if self.topic { Vec::new() } else { names::risks(label) };
        found.sort_unstable();
        if names::doubtful(label) && !found.is_empty() {
            found = vec![Risk::Unclear];
        }
        if names::file(label) || self.app.kind == hands::Kind::Files && opens(label) {
            found.push(Risk::Open);
        }
        // Nobody knows more of that than that it is something.
        if found.iter().any(|r| *r != Risk::Unclear) && names::binds(label) {
            found.push(Risk::Unclear);
        }
        found
    }

    /// What it is where its name says nothing. On a page "Save" keeps something, and "Create" may do more than that.
    fn unknown(&self) -> Fact<'v> {
        let label = &self.c.label;
        let saves = SAVES.names(label) || SAVES_CHANGES.names(label);
        let known = saves && self.c.in_page() && self.c.role == Role::Button && !self.more;
        let unclear = (self.named.is_empty() && !known).then_some(Risk::Unclear);
        Fact::from(keeps(self.c).then_some(Risk::Keep).into_iter().chain(unclear))
    }

    /// What the window warns of, for whatever is used there.
    fn warnings(&self) -> Fact<'v> {
        let warnings: Vec<&str> = self.texts.iter().copied().filter(|t| self.warns(t)).collect();
        let costs = warnings.iter().any(|t| self.prices.cost(t)).then_some(Risk::Pay);
        let found = warnings.iter().flat_map(|t| risks(t)).chain(costs).collect();
        let says = if self.small && self.dialog {
            self.texts.iter().copied().filter(|t| sentence(t) || self.warns(t)).collect()
        } else {
            warnings
        };
        Fact { risks: found, says, ..Fact::default() }
    }

    /// Everything the window says, in lists too: that is what an answer agrees to.
    fn agreed(&self) -> Fact<'v> {
        // Nothing is done in what is only listed there, nor by the name of a list: "Format".
        let keeps = self.kind == Kind::Keeps;
        let mut says = said_around(self.app, self.around, self.c, !keeps);
        says.retain(|t| !keeps || !names::thing(t));
        Fact { risks: agreed(&says, &self.prices), says, ..Fact::default() }
    }

    /// It agrees to what is filled in and chosen as well, and to what else has a name there: terms behind a link, a
    /// recipient that is a button.
    fn filled(&self) -> Fact<'v> {
        let mut found = Vec::new();
        for set in self.around.iter().filter(|o| o.id != self.c.id && (sets(o) || other(o))) {
            found.push(Risk::Unclear);
            found.extend(does(set, None, &self.prices));
        }
        Fact::from(found)
    }

    /// A button also does what is chosen in every dialog that is open there: "Send" beside a ticked "Delete original", or
    /// in one that only asks once more. What else stands there is no part of it: another button, what is written in a
    /// field, or the name of a row.
    fn chosen(&self) -> Fact<'v> {
        let all = &self.view.controls;
        let is = |o: &Control| sets(o) && !writes_only(o) && o.id != self.c.id;
        let is = |o: &Control| is(o) && (!in_list(o) || self.kind == Kind::Keeps);
        let open = in_dialogs(all).filter(|(_, o)| is(o) && self.view.dialog(self.c.id).is_some());
        Fact::from(open.flat_map(|(at, set)| {
            let unread = set.tick.is_some() && blank(&set.label) && !idle(set);
            // An answer has every text around it already.
            let told = || {
                matches!(self.kind, Kind::Agrees | Kind::Makes) && self.around.iter().any(|o| o.id == set.id)
            };
            let about = about(all, at).filter(|_| !told());
            does(set, about, &self.prices).into_iter().chain(unread.then_some(Risk::Unread))
        }))
    }

    /// Nobody knows what a picture says that couldn't be read.
    fn picture(&self) -> Fact<'v> {
        let all = self.kind == Kind::Agrees && (self.dialog || self.small);
        Fact::from(nameless(self.around, self.c.id, all, true).then_some(Risk::Unread))
    }

    /// What wasn't read and would count for this step: its name, what is close, and for an answer all that is there.
    fn unread(&self) -> Option<Risk> {
        let answers = matches!(self.kind, Kind::Agrees | Kind::Refuses);
        let any = answers && (self.view.lacks(self.around) || nameless(self.around, self.c.id, true, false));
        if any || !legible(self.c) || close::unread(self.view, self.around, self.c) {
            return Some(Risk::Unread);
        }
        self.partly().then_some(Risk::Unclear)
    }

    /// Whether something that could be about it wasn't read. A platform tells no empty text.
    fn partly(&self) -> bool {
        self.view.lacks(self.around) || nameless(self.around, self.c.id, self.dialog || self.small, false)
    }

    /// What a refusal ends.
    fn refused(&self) -> Fact<'v> {
        // In a dialog with something to fill in or to commit it only drops that.
        let commits = |l: &str| names::commits(l) || !names::worded(l).is_empty();
        let fills = |o: &Control| o.role.writes() || o.role == Role::Button && commits(&o.label);
        let form = self.dialog && self.around.iter().any(|o| o.id != self.c.id && fills(o));
        let all = said_around(self.app, self.around, self.c, true);
        Fact { risks: refused(&all, &self.c.label, form), says: self.sentences(), ..Fact::default() }
    }

    /// "Replace the old one?", or a dialog called "Delete recurring event". In a large window a question is about something
    /// else.
    fn saved(&self) -> Fact<'v> {
        if !self.dialog {
            return Fact::default();
        }
        let mut says = self.sentences();
        says.retain(|t| !unsaved(t));
        let title = self.around.first().map_or_else(Vec::new, |dialog| risks(&dialog.label));
        Fact { risks: [asked_of(&says, &self.prices), title].concat(), says, ..Fact::default() }
    }
}
