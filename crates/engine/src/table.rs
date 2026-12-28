//! What an agent may do: every rule there is about it, and the one way they combine.
//!
//! 1. What a step does and where it does it are answered apart, and all of it has to be allowed.
//! 2. In one layer the closest rule counts: one for this button, for this place, for every place, for everything,
//!    and then the layer's level. Of two just as close, the stricter. A rule for a button never lifts a "never".
//! 3. Of the layers, the strictest counts.
//! 4. What couldn't be read is asked about where anything is at "never", since it could be that.
//! 5. A yes of the person's turns an "ask" into an "allow", and never a "never".

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, LazyLock};

use crate::chord::Chord;
use crate::deed::No;
use crate::hands::{App, Kind, Moment, Ticket};
use crate::jobs::Jobs;
use crate::letters::readable;
use crate::list::distinct;
use crate::place::{Place, Site};
use crate::rules::{Answer, By, Caller, From, Layer, Level, Rule, WHATS, What, Where, Whose, today};
use crate::text::plain;
use crate::told::Told;

/// Says that a rule allows `upload` and that this is a file, which takes one for its folder and website.
pub(crate) const FILES: &str = "always/files";

/// What has to be allowed: doing this there, or being there at all.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Need {
    pub(crate) what: Option<What>,
    /// One place that a step is done in: the app, or a website in it.
    pub(crate) spot: Where,
}

/// Which button a step is about, for rules that are for one.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Button {
    /// The names of everything it uses, as they are compared.
    pub(crate) names: Vec<String>,
    /// What a rule for it calls it.
    pub(crate) name: String,
    /// With all that is filled in around it.
    pub(crate) exactly: Option<String>,
    /// Whatever is filled in: only for as long as a job.
    pub(crate) anyhow: Option<String>,
}

/// What a step is, as far as rules go.
#[derive(Clone, Default, Debug)]
pub(crate) struct Deed {
    pub(crate) app: String,
    /// The websites it is on, a frame's own first.
    pub(crate) sites: Vec<Site>,
    /// Those it goes to. [`Where::AnySite`] if that can't be told: what is there is judged when it is.
    pub(crate) to: Vec<Where>,
    pub(crate) whats: Vec<What>,
    /// Whether its name, a warning or an address couldn't be read: it could be anything that is never allowed there.
    pub(crate) unread: bool,
    /// Whether it gives a website a file through the system's own window, which nothing wider than a yes to one folder
    /// allows an agent that asks.
    pub(crate) gives: bool,
    pub(crate) button: Button,
}

/// What the table says, and which rules said so.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Ruling {
    pub(crate) answer: Answer,
    /// The rules that made it so: all that allowed it, or the ones that didn't.
    pub(crate) by: Vec<By>,
    /// Those that allowed a part of it, whatever came of the rest.
    pub(crate) lets: Vec<By>,
    /// What the person has to be asked about, or what is never allowed.
    pub(crate) open: Vec<Need>,
}

/// A rule that let something through or stopped it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ruled {
    /// The step it was for, counted from 1; 0 for being in the app or on a website at all.
    pub step: usize,
    /// The rules. Of those from here `person` is their yes in this call, and `job` one for the whole job.
    pub by: Vec<By>,
    /// Whether they let it through.
    pub allowed: bool,
}

/// The rules for one call, with what the person says on the way.
pub struct Table {
    caller: Caller,
    /// What they have agreed to for this call.
    said: Vec<Rule>,
    /// What they have agreed to for the whole job, and how often they had stopped everything when the call began. It is
    /// looked at each time, since it can end in the middle of the call.
    jobs: Option<(Arc<Jobs>, u64)>,
    log: RefCell<Vec<Ruled>>,
    /// The step being done, counted from 1.
    pub(crate) step: usize,
    /// The keys it presses, whatever the menu calls them.
    pub(crate) chord: Option<Chord>,
    /// When the read began that the agent was shown last, before this call.
    pub(crate) shown: Option<Moment>,
    /// Whether this agent has used nothing yet in the window that a key goes to.
    pub(crate) strange: Cell<bool>,
    /// Whether the page that a step is on keeps by itself what is chosen there.
    pub(crate) kept: Cell<bool>,
}

/// The websites that need an answer of their own. In an app that is no browser, a page that is no website's is the
/// app's own.
pub(crate) fn sites(app: &App, place: &Place) -> Vec<Site> {
    let own = |s: &&Site| app.kind != Kind::Browser && *s == &Site::Local;
    place.sites().into_iter().filter(|s| !own(s)).cloned().collect()
}

impl Table {
    /// The rules for this caller, with what the person said yes to.
    pub fn new(caller: Caller, said: Vec<Rule>) -> Table {
        let (chord, shown, strange, kept) = (None, None, Cell::default(), Cell::default());
        Table { caller, said, jobs: None, log: RefCell::default(), step: 0, chord, shown, strange, kept }
    }

    /// The rules for a call that began after this many stops.
    pub(crate) fn during(caller: Caller, jobs: &Arc<Jobs>, stops: u64) -> Table {
        let jobs = Some((Arc::clone(jobs), stops));
        let mut table = Table { jobs, ..Table::new(Caller::default(), Vec::new()) };
        table.renew(caller);
        table
    }

    /// From here on these rules hold, and none that came before. What the person said yes to in this call stays, and so
    /// does what was noted: a rule that counts once has counted.
    pub(crate) fn renew(&mut self, mut caller: Caller) {
        // Nobody could say when such a yes ends, so there is none.
        let clocks = self.jobs.as_ref().is_some_and(|(jobs, _)| jobs.clocks().is_some());
        caller.job = caller.job.filter(|_| !caller.until_closed || clocks);
        self.caller = caller;
    }

    /// Whether the step's keys put in text or take some out.
    pub(crate) fn puts(&self) -> bool {
        self.chord.as_ref().is_some_and(Chord::puts)
    }

    /// A number for who is asking, by what the server knows and not by a name they chose.
    pub(crate) fn agent(&self, ticket: Ticket) -> u64 {
        // Nobody can choose what comes to another's number.
        static KEYS: LazyLock<RandomState> = LazyLock::new(RandomState::new);
        let agent = self.caller.agent.as_ref();
        KEYS.hash_one((agent, agent.is_none().then_some(ticket)))
    }

    /// Where what an agent typed is noted, and which agent this is.
    pub(crate) fn typist(&self) -> Option<(&Jobs, &Whose)> {
        Some((&*self.jobs.as_ref()?.0, self.caller.agent.as_ref()?))
    }

    fn date(&self) -> u64 {
        self.jobs.as_ref().map_or_else(today, |(jobs, _)| jobs.date())
    }

    /// The person's yeses that count now.
    fn yeses(&self) -> Vec<Rule> {
        let job = self.jobs.iter().flat_map(|(jobs, _)| jobs.of(&self.caller));
        self.said.iter().cloned().chain(job).collect()
    }

    fn layers(&self) -> impl Iterator<Item = (From, &Layer)> {
        let sent = self.caller.layers.iter().enumerate().map(|(i, l)| (From::Layer(i), l));
        sent.chain(self.caller.own.iter().map(|l| (From::Here, l)))
    }

    pub(crate) fn caller(&self) -> &Caller {
        &self.caller
    }

    /// What it says of a step.
    pub(crate) fn rule(&self, deed: &Deed) -> Ruling {
        self.rule_at(deed, self.date())
    }

    pub(crate) fn rule_at(&self, deed: &Deed, date: u64) -> Ruling {
        let app = Where::App(deed.app.clone());
        let sites = || deed.sites.iter().cloned().map(Where::Site).chain(deed.to.iter().cloned());
        let spots = || std::iter::once(app.clone()).chain(sites());
        let whats = std::iter::once(None).chain(deed.whats.iter().copied().map(Some));
        let needs = whats.flat_map(|what| spots().map(move |spot| Need { what, spot }));
        // Nobody speaks for it.
        let none = if self.layers().next().is_none() { Answer::Never } else { Answer::Allow };
        let mut all = Ruling { answer: none, by: Vec::new(), lets: Vec::new(), open: Vec::new() };
        for need in needs {
            // On a website what is done there is the website's to answer, and the app's only by a rule about apps.
            let named = need.what.is_some() && need.spot == app && sites().next().is_some();
            let Some((answer, by)) = self.answer(&need, deed, named, date) else { continue };
            if answer == Answer::Allow {
                all.lets.extend(by);
                continue;
            }
            if answer > all.answer {
                all = Ruling { answer, by: Vec::new(), open: Vec::new(), ..all };
            }
            if answer == all.answer {
                all.open.push(need);
                all.by.extend(by);
            }
        }
        if all.answer == Answer::Allow {
            all.by.clone_from(&all.lets);
        }
        Ruling { by: distinct(all.by), lets: distinct(all.lets), ..all }
    }

    /// Whether a rule wants to be asked about this button by its name.
    pub(crate) fn asks_for(&self, deed: &Deed) -> bool {
        let named = |r: &Rule| r.control.as_ref().is_some_and(|c| deed.button.names.contains(&named(c)));
        self.layers().any(|(_, l)| l.rules.iter().any(|r| r.answer == Answer::Ask && named(r)))
    }

    /// Whether every website may be read, so that the name of any page may be told.
    pub(crate) fn opens_all(&self, unknown: &Deed) -> bool {
        let closes = |r: &Rule| {
            let site = matches!(r.place, Some(Where::Site(_) | Where::Under(_)));
            site && r.answer != Answer::Allow && matches!(r.what, None | Some(What::See))
        };
        let mut rules = self.layers().flat_map(|(_, l)| &l.rules);
        self.rule(unknown).answer == Answer::Allow && !rules.any(closes)
    }

    /// What it says of one thing in one place. Nothing if only a rule about places would count, and there is none.
    fn answer(&self, need: &Need, deed: &Deed, named: bool, date: u64) -> Option<(Answer, Vec<By>)> {
        let button = &deed.button;
        let exactly = Button { anyhow: None, ..button.clone() };
        let by = |from, r: &Rule| By { from, id: r.id.clone() };
        let answers: Vec<(Answer, By)> = self.counting(need, &exactly, named, date).collect();
        let gives = deed.gives && need.what == Some(What::Upload) && self.caller.level() == Level::Ask;
        let hides = deed.unread && need.what == Some(What::Unclear);
        let nevers = if hides { self.nevers(&need.spot, named, date) } else { Vec::new() };
        let said = answers.iter().map(|a| a.0).max();
        let (answer, mut all) = match said {
            None | Some(Answer::Allow) if !nevers.is_empty() => (Answer::Ask, nevers),
            Some(Answer::Allow) if gives => (Answer::Ask, vec![By::here(FILES)]),
            _ => (said?, answers.into_iter().filter(|a| Some(a.0) == said).map(|a| a.1).collect()),
        };
        if answer == Answer::Ask {
            let covers = |r: &&Rule, button: &Button| {
                let there = r.place.as_ref().is_none_or(|w| w.names(&need.spot) || w.is_any(&need.spot));
                r.what == need.what && there && r.presses(button) && self.lives(r, From::Kept, date)
            };
            let kept = self.caller.kept.iter().filter(|r| covers(r, &exactly));
            let one = |r: &&Rule| !gives || r.control.is_some() && matches!(r.place, Some(Where::Site(_)));
            let (kept, wide): (Vec<&Rule>, Vec<&Rule>) = kept.partition(one);
            let kept = kept.first().map(|r| by(From::Kept, r));
            let covers = |r: &&Rule| covers(r, button) && !(gives && r.control.is_none());
            let said = || self.yeses().iter().find(covers).map(|r| by(From::Here, r));
            if let Some(yes) = kept.or_else(said) {
                return Some((Answer::Allow, vec![yes]));
            }
            all.extend(wide.first().map(|_| By::here(FILES)));
        }
        Some((answer, all))
    }

    /// The rule of each layer that counts, if it has one.
    fn counting(
        &self,
        need: &Need,
        button: &Button,
        named: bool,
        date: u64,
    ) -> impl Iterator<Item = (Answer, By)> {
        self.layers().filter_map(move |(from, l)| {
            let rule = in_layer(l, need, button, named, &|r| self.lives(r, from, date))?;
            // A level's rules are the same for everyone.
            let its = l.rules.iter().any(|r| std::ptr::eq(r, rule));
            Some((rule.answer, By { from: if its { from } else { From::Here }, id: rule.id.clone() }))
        })
    }

    /// The rules that say never there to something that is done, or to a button by its name.
    fn nevers(&self, spot: &Where, named: bool, date: u64) -> Vec<By> {
        let deeds = WHATS.iter().filter(|(w, _)| !matches!(w, What::See | What::Front | What::Unclear));
        let mut all: Vec<(What, Button)> = deeds.map(|(what, _)| (*what, Button::default())).collect();
        for rule in self.layers().flat_map(|(_, l)| &l.rules).filter(|r| r.answer == Answer::Never) {
            let names: Vec<String> = rule.control.iter().map(|name| crate::table::named(name)).collect();
            if !names.is_empty() {
                all.push((rule.what.unwrap_or(What::Unclear), Button { names, ..Button::default() }));
            }
        }
        let mut by: Vec<(Answer, By)> = Vec::new();
        for (what, button) in all {
            let need = Need { what: Some(what), spot: spot.clone() };
            by.extend(self.counting(&need, &button, named, date));
        }
        distinct(by.into_iter().filter(|(answer, _)| *answer == Answer::Never).map(|(_, rule)| rule))
    }

    fn lives(&self, rule: &Rule, from: From, date: u64) -> bool {
        // Each call was lent one time, for one step with all its parts: showing a list, choosing, closing it.
        let another = |r: &Ruled| r.step > 0 && r.step != self.step;
        let names = |r: &Ruled| r.by.iter().any(|b| b.from == from && b.id == rule.id);
        let spent = || self.log.borrow().iter().any(|r| another(r) && r.allowed && names(r));
        rule.counts_at(date) && rule.times.is_none_or(|n| n > 0 && !spent())
    }

    /// The person agreed to it, for this call or for the whole job.
    pub(crate) fn agreed(&mut self, rule: Rule, for_job: bool) {
        match &self.jobs {
            Some((jobs, stops)) if for_job => {
                jobs.keep(&self.caller, Rule { id: "job".into(), ..rule }, *stops);
            }
            _ => self.said.push(rule),
        }
    }

    /// Notes which rules counted. That a page may be read is noted once, however often it is. A rule that lets a step
    /// through is noted before the step is done: if that breaks off, nobody can say that it wasn't.
    pub(crate) fn note(&self, step: usize, by: &[By], allowed: bool) {
        let mut log = self.log.borrow_mut();
        let ruled = Ruled { step, by: by.to_vec(), allowed };
        if !by.is_empty() && (step > 0 || !log.contains(&ruled)) {
            log.push(ruled);
        }
    }

    /// Notes which rules said no, and says why to the agent.
    pub(crate) fn refuse(&self, step: usize, no: No) -> String {
        self.note(step, &no.by, false);
        no.why
    }

    /// How much is noted.
    pub(crate) fn noted(&self) -> usize {
        self.log.borrow().len()
    }

    /// Takes back what was noted since: it is certain that nothing was done by it.
    pub(crate) fn take_back(&self, noted: usize) {
        self.log.borrow_mut().truncate(noted);
    }

    /// Notes which rules let a window be read, and which didn't.
    pub(crate) fn read(&self, told: &Told) {
        self.note(0, &told.by, true);
        told.withheld.iter().for_each(|w| self.note(0, &w.ruling.by, false));
    }

    /// For how many steps each rule counted that came with the call: at least one, also if they only read by it. And
    /// all that was noted.
    pub(crate) fn used(self) -> (BTreeMap<String, u64>, Vec<Ruled>) {
        let log = self.log.into_inner();
        let mut used: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for ruled in &log {
            for by in ruled.by.iter().filter(|by| by.from != From::Here) {
                used.entry(by.id.clone()).or_default().extend((ruled.step > 0).then_some(ruled.step));
            }
        }
        (used.into_iter().map(|(id, steps)| (id, steps.len().max(1) as u64)).collect(), log)
    }
}

/// The rule of a layer that counts, of those that live.
fn in_layer<'l>(
    layer: &'l Layer,
    need: &Need,
    button: &Button,
    named: bool,
    lives: &dyn Fn(&Rule) -> bool,
) -> Option<&'l Rule> {
    let strictest = |rules: &'l [Rule], fits: &dyn Fn(&Rule) -> bool| {
        // A rule for a button can leave out what it does: a person can't know what we call it. It says nothing of
        // being in its place.
        let about = |r: &Rule| match r.control {
            Some(_) => need.what.is_some() && (r.what.is_none() || r.what == need.what),
            None => r.what == need.what,
        };
        rules.iter().filter(|r| about(r) && lives(r) && fits(r)).max_by_key(|r| r.answer)
    };
    let at = |r: &Rule, is: &dyn Fn(&Where) -> bool| r.place.as_ref().is_some_and(is);
    // The closest of these: for this very place, for every place, and what holds where there is none. Those that hold
    // on another port, or for a website that can't be told, only add to it: each can be about this one.
    let closest = |of: &dyn Fn(&Rule) -> bool, none: &dyn Fn() -> Option<&'l Rule>| {
        let own = strictest(&layer.rules, &|r| of(r) && at(r, &|w| w.names(&need.spot)));
        let own = own.or_else(|| strictest(&layer.rules, &|r| of(r) && at(r, &|w| w.is_any(&need.spot))));
        let adds = |w: &Where| w.on_port(&need.spot) || w.may_be(&need.spot);
        let more = strictest(&layer.rules, &|r| of(r) && r.answer != Answer::Allow && at(r, &adds));
        own.or_else(none).into_iter().chain(more).max_by_key(|r| r.answer)
    };
    let everywhere = |r: &Rule| r.control.is_none() && r.place.is_none();
    let level = |r: &Rule| r.place.is_none() || at(r, &|w| w.is_any(&need.spot));
    let wide = || strictest(&layer.rules, &everywhere).or_else(|| strictest(layer.level.rules(), &level));
    let whole = closest(&|r| r.control.is_none(), &|| if named { None } else { wide() });
    let this = closest(&|r| r.control.is_some() && r.presses(button), &|| None);
    match (this, whole) {
        (Some(_), Some(never)) if never.answer == Answer::Never => Some(never),
        (this, whole) => this.or(whole),
    }
}

/// A button's name as rules compare it: as a person reads it, whatever is hidden in it and however wide its spaces are.
pub(crate) fn named(label: &str) -> String {
    plain(&readable(label).split_whitespace().collect::<Vec<_>>().join(" "))
}
