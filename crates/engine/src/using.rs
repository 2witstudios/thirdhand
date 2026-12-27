//! What it comes to when a button is used, or a command is chosen from one.

use crate::choosing::at_once;
use crate::close;
use crate::deeds::acts;
use crate::draft::{SMALL, nameless, other};
use crate::found::Found;
use crate::habit::habit;
use crate::hands::{self, App};
use crate::money::amounts;
use crate::names::{self, Answers, answers};
use crate::place::Site;
use crate::price::Prices;
use crate::reach::MANY;
use crate::risk::{Risk, blank, legible, opens, quoted, title, told};
use crate::saving::{saves_more, sets};
use crate::says::{agreed, asked_beside, asked_of, refused, risks, said_around, scope, sentence};
use crate::view::{Control, Role, Tick, View};

/// Whether using it chooses it, or turns it on or off.
pub(crate) fn chooses(c: &Control) -> bool {
    matches!(c.role, Role::Checkbox | Role::Radio | Role::Switch)
}

/// Whether anything about it can be remembered. On a website only if it can be told
/// whose it is.
pub(crate) fn kept(c: &Control) -> bool {
    c.place.sites().iter().all(|site| matches!(site, Site::Host(_)))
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
    let read = |c: &Control| legible(c) && !close::unread(view, &view.controls, c, false);
    found.extend((!all.iter().all(read)).then_some(Risk::Unread));
    Found::all(found, String::new()).into_iter().collect()
}

/// A control that does something when it is used. It runs if its name is known.
pub(crate) fn used(app: &App, c: &Control, view: &View) -> Option<Found> {
    used_in(app, c, view, scope(app, view, Some(c)))
}

/// The same for one that may be a command of the window without a button there: File > Save. Every source below is asked
/// for what it knows, and none of them knows of another. All that they find counts; only [`Kind::lets_off`] leaves
/// something out.
pub(crate) fn used_in(app: &App, c: &Control, view: &View, around: &[Control]) -> Option<Found> {
    let step = Step::of(app, c, view, around);
    let mut all = Fact::default();
    for (source, find) in SOURCES {
        if !step.kind.lets_off(source) {
            let fact = find(&step);
            all.risks.extend(fact.risks);
            all.says.extend(fact.says);
            all.to.extend(fact.to);
        }
    }
    let only_goes = !all.to.is_empty() && all.risks.iter().all(|r| matches!(r, Risk::Go | Risk::Unread));
    let title = match &all.to[..] {
        [site] if only_goes => format!("open and use {site} with the link {}", title(c)),
        _ => title(c),
    };
    let mut found = Found::all(all.risks, title)?;
    // "Yes" in a window that says nothing would be a yes to any other of that kind.
    let shown = !(view.cut || step.more || names::agrees(&c.label) && all.says.is_empty());
    if !only_goes && kept(c) && shown && !at_once(&step.texts) && told(&c.label) {
        let what = vec![c.role.word().to_owned(), c.label.clone()];
        found.habit = habit(app, view, around, Some(c.id), what);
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

/// Something that knows a part of what a step comes to.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    Address,
    Name,
    Value,
    Unknown,
    Warnings,
    Agreed,
    Filled,
    Picture,
    Refused,
    Saved,
    Unread,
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

type Finds = for<'s, 'v> fn(&'s Step<'v>) -> Fact<'v>;

const SOURCES: [(Source, Finds); 11] = [
    (Source::Name, |s| s.name()),
    (Source::Value, |s| s.value()),
    (Source::Agreed, |s| s.agreed()),
    (Source::Filled, |s| s.filled()),
    (Source::Picture, |s| s.picture()),
    (Source::Refused, |s| s.refused()),
    (Source::Saved, |s| s.saved()),
    (Source::Warnings, |s| s.warnings()),
    (Source::Unread, |s| Fact::from(s.unread())),
    (Source::Unknown, |s| Fact::from(s.unnamed.then_some(Risk::Unclear))),
    (Source::Address, |s| s.address()),
];

impl Kind {
    /// All that is ever left out, and why. Where it leads never is, nor what stands on it beside its name.
    fn lets_off(self, source: Source) -> bool {
        match source {
            Source::Address => false,
            // What a topic speaks of is only read.
            Source::Name | Source::Value => self == Kind::Looks,
            // What its window says of an answer is all told by what it agrees to, or refuses.
            Source::Warnings => self != Kind::Does,
            Source::Agreed | Source::Filled => self != Kind::Agrees,
            // Icons without a name are everywhere, and none of them changes what "Copy" or "Cancel" does.
            Source::Picture => !matches!(self, Kind::Agrees | Kind::Does),
            Source::Refused => self != Kind::Refuses,
            Source::Saved => self != Kind::Saves,
            Source::Unknown => self != Kind::Does,
            // Whatever wasn't read can be the question, or a warning. In a dialog nothing is one of these two then; no
            // long page is ever read whole.
            Source::Unread => matches!(self, Kind::Known | Kind::Looks),
        }
    }
}

impl<'v> From<Option<Risk>> for Fact<'v> {
    fn from(risk: Option<Risk>) -> Fact<'v> {
        Fact { risks: risk.into_iter().collect(), ..Fact::default() }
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
    /// Whether no word in its name is known.
    unnamed: bool,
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
            unnamed: false,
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
        step.unnamed = step.name().risks.is_empty() && step.value().risks.is_empty();
        step.kind = match answer {
            _ if step.topic && (c.role != Role::Link || c.leads.is_some()) => Kind::Looks,
            _ if agrees => Kind::Agrees,
            Some(_) => Kind::Refuses,
            None if names::saves(&c.label) && !step.more && !saves_more(app, around, Some(c)) => Kind::Saves,
            None if step.is_known() => Kind::Known,
            None => Kind::Does,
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
        self.unnamed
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
        let to = self.c.leads.iter().filter(|_| self.c.role == Role::Link && !self.c.stays());
        let to: Vec<Site> = to.cloned().collect();
        let unread = to.contains(&Site::Untold).then_some(Risk::Unread);
        Fact { risks: to.iter().map(|_| Risk::Go).chain(unread).collect(), to, ..Fact::default() }
    }

    /// What its name says that it does.
    fn name(&self) -> Fact<'v> {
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
        Fact { risks: found, ..Fact::default() }
    }

    /// What else stands on it.
    fn value(&self) -> Fact<'v> {
        let value = if self.more { self.c.value.trim() } else { "" };
        let unknown = (self.more && names::saves(&self.c.label)).then_some(Risk::Unclear);
        Fact { risks: names::risks(value).into_iter().chain(unknown).collect(), ..Fact::default() }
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
        let says = said_around(self.app, self.around, self.c, true);
        Fact { risks: agreed(&says, &self.prices), says, ..Fact::default() }
    }

    /// It agrees to what is filled in and chosen as well, and to what else has a name there: terms behind a link, a
    /// recipient that is a button.
    fn filled(&self) -> Fact<'v> {
        let mut found = Vec::new();
        for set in self.around.iter().filter(|o| o.id != self.c.id && (sets(o) || other(o))) {
            found.push(Risk::Unclear);
            // Nobody agrees to a box that isn't ticked.
            if set.tick == Some(Tick::Off) {
                continue;
            }
            let label = if set.role.writes() && names::detail(&set.label) { "" } else { &set.label };
            found.extend(risks(label).into_iter().chain(risks(&set.value)));
            let costs = self.prices.cost(&set.label) || self.prices.cost(&set.value);
            found.extend(costs.then_some(Risk::Pay));
        }
        Fact { risks: found, ..Fact::default() }
    }

    /// Nobody knows what a picture says that couldn't be read.
    fn picture(&self) -> Fact<'v> {
        let all = self.kind == Kind::Agrees && (self.dialog || self.small);
        let close = self.kind == Kind::Agrees || close::unread(self.view, self.around, self.c, true);
        let risk = if close { Risk::Unread } else { Risk::Unclear };
        Fact::from(nameless(self.around, self.c.id, all, true).then_some(risk))
    }

    /// What wasn't read and would count for this step: its name, what is close, and for an answer all that is there.
    fn unread(&self) -> Option<Risk> {
        let answers = matches!(self.kind, Kind::Agrees | Kind::Refuses);
        let any = answers && (self.view.cut || nameless(self.around, self.c.id, true, false));
        if any || !legible(self.c) || close::unread(self.view, self.around, self.c, false) {
            return Some(Risk::Unread);
        }
        self.partly().then_some(Risk::Unclear)
    }

    /// Whether something that could be about it wasn't read. A platform tells no empty text.
    fn partly(&self) -> bool {
        self.view.cut || nameless(self.around, self.c.id, self.dialog || self.small, false)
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

    /// "Replace the old one?" In a large window that is about something else.
    fn saved(&self) -> Fact<'v> {
        if !self.dialog {
            return Fact::default();
        }
        let says = self.sentences();
        Fact { risks: asked_of(&says, &self.prices), says, ..Fact::default() }
    }
}

/// A command from a button that opens a list of them: Share, then Mail. It is a button like any other, with
/// a name in two parts.
pub(crate) fn command(app: &App, of: &Control, option: &Control, view: &View) -> Option<Found> {
    let c = Control {
        place: if option.in_page() { option.place.clone() } else { of.place.clone() },
        ..option.clone()
    };
    let mut found = names::risks(&of.label);
    if found.is_empty()
        && names::sorts(&of.label)
        && names::risks(&option.label).is_empty()
        && !acts(&option.label)
        && told(&c.label)
    {
        return None;
    }
    let one = used(app, &c, view);
    let (says, habit) = one.as_ref().map_or((Vec::new(), None), |f| (f.says.clone(), f.habit.clone()));
    found.extend(one.into_iter().flat_map(|f| f.risks));
    found.extend((!found.is_empty() && !told(&of.label)).then_some(Risk::Unread));
    let name = [&of.label, &option.label].map(|l| if blank(l) { "no name" } else { l });
    let mut found = Found::all(found, quoted(&name.join(" > ")))?;
    found.says = says;
    found.habit = habit.filter(|_| told(&of.label)).map(|h| h.listed(&of.label));
    Some(found)
}
