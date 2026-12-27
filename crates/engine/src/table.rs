//! What an agent may do: every rule there is about it, and the one way they combine.
//!
//! 1. What a step does and where it does it are answered apart, and all of it has to be allowed.
//! 2. In one layer the closest rule counts: one for this button, for this place, for every place, for everything,
//!    and then the layer's level. Of two just as close, the stricter. A rule for a button never lifts a "never".
//! 3. Of the layers, the strictest counts.
//! 4. What couldn't be read is asked about where anything is at "never", since it could be that.
//! 5. A yes of the person's turns an "ask" into an "allow", and never a "never".

use std::collections::{BTreeMap, BTreeSet};

use crate::hands::{App, Kind};
use crate::letters::readable;
use crate::place::{Place, Site};
use crate::rules::{Answer, Caller, Layer, Level, Rule, What, Where, today};
use crate::text::plain;
use crate::told::Told;

/// All that a step can do to something, whether it was recognised or not.
const DEEDS: [What; 9] = [
    What::Change,
    What::Send,
    What::Delete,
    What::Pay,
    What::Publish,
    What::Install,
    What::Share,
    What::Upload,
    What::SignIn,
];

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
#[derive(Clone, Debug)]
pub(crate) struct Deed {
    pub(crate) app: String,
    /// The websites it is on, a frame's own first.
    pub(crate) sites: Vec<Site>,
    /// Those it goes to. [`Where::AnySite`] if that can't be told: what is there is judged when it is.
    pub(crate) to: Vec<Where>,
    pub(crate) whats: Vec<What>,
    /// Whether its name, a warning or an address couldn't be read: it could be anything that is never allowed there.
    pub(crate) unread: bool,
    pub(crate) button: Button,
}

/// What the table says, and which rules said so.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Ruling {
    pub(crate) answer: Answer,
    /// The rules that made it so: all that allowed it, or the ones that didn't.
    pub(crate) by: Vec<String>,
    /// Those that allowed a part of it, whatever came of the rest.
    pub(crate) lets: Vec<String>,
    /// What the person has to be asked about, or what is never allowed.
    pub(crate) open: Vec<Need>,
}

/// A rule that let something through or stopped it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ruled {
    /// The step it was for, counted from 1; 0 for being in the app or on a website at all.
    pub step: usize,
    /// The rules, by their names. `person` is their yes in this call, and `job` one for the whole job.
    pub by: Vec<String>,
    /// Whether they let it through.
    pub allowed: bool,
}

/// The rules for one call, with what the person says on the way.
pub struct Table {
    caller: Caller,
    /// What they have agreed to: for this call, and before that for this job.
    said: Vec<Rule>,
    /// The part of it that holds for the whole job.
    job: Vec<Rule>,
    pub(crate) log: Vec<Ruled>,
    /// The step being done, counted from 1.
    pub(crate) step: usize,
    clock: Box<dyn Fn() -> u64>,
}

/// The websites that need an answer of their own. In an app that is no browser, a page that is no website's is the
/// app's own.
pub(crate) fn sites(app: &App, place: &Place) -> Vec<Site> {
    let own = |s: &&Site| app.kind != Kind::Browser && *s == &Site::Local;
    place.sites().into_iter().filter(|s| !own(s)).cloned().collect()
}

impl Table {
    /// The rules for this caller, with what they were allowed for this job before.
    pub fn new(caller: Caller, job: Vec<Rule>) -> Table {
        Table { caller, said: job, job: Vec::new(), log: Vec::new(), step: 0, clock: Box::new(today) }
    }

    /// The same, going by this clock.
    pub(crate) fn by(self, clock: impl Fn() -> u64 + 'static) -> Table {
        Table { clock: Box::new(clock), ..self }
    }

    pub(crate) fn caller(&self) -> &Caller {
        &self.caller
    }

    /// Whether there is anything at all that it may do.
    pub(crate) fn is_off(&self) -> bool {
        self.caller.layers.is_empty() || self.caller.layers.iter().any(|l| l.level == Level::Off)
    }

    /// What it says of a step.
    pub(crate) fn rule(&self, deed: &Deed) -> Ruling {
        self.rule_at(deed, (self.clock)())
    }

    pub(crate) fn rule_at(&self, deed: &Deed, date: u64) -> Ruling {
        let app = Where::App(deed.app.clone());
        let sites = || deed.sites.iter().cloned().map(Where::Site).chain(deed.to.iter().cloned());
        let spots = || std::iter::once(app.clone()).chain(sites());
        let whats = std::iter::once(None).chain(deed.whats.iter().copied().map(Some));
        let needs = whats.flat_map(|what| spots().map(move |spot| Need { what, spot }));
        // Nobody speaks for it.
        let none = if self.caller.layers.is_empty() { Answer::Never } else { Answer::Allow };
        let mut all = Ruling { answer: none, by: Vec::new(), lets: Vec::new(), open: Vec::new() };
        let add = |to: &mut Vec<String>, by: &[String]| {
            by.iter().for_each(|id| {
                if !to.contains(id) {
                    to.push(id.clone())
                }
            });
        };
        for need in needs {
            // On a website what is done there is the website's to answer, and the app's only by a rule about apps.
            let named = need.what.is_some() && need.spot == app && sites().next().is_some();
            let Some((answer, by)) = self.answer(&need, deed, named, date) else { continue };
            if answer == Answer::Allow {
                add(&mut all.lets, &by);
                continue;
            }
            if answer > all.answer {
                all = Ruling { answer, by: Vec::new(), open: Vec::new(), ..all };
            }
            if answer == all.answer {
                all.open.push(need);
                add(&mut all.by, &by);
            }
        }
        if all.answer == Answer::Allow {
            all.by.clone_from(&all.lets);
        }
        all
    }

    /// Whether every website may be read, so that the name of any page may be told.
    pub(crate) fn opens_all(&self, unknown: &Deed) -> bool {
        let closes = |r: &Rule| {
            let site = matches!(r.place, Some(Where::Site(_) | Where::Under(_)));
            site && r.answer != Answer::Allow && matches!(r.what, None | Some(What::See))
        };
        let mut rules = self.caller.layers.iter().flat_map(|l| &l.rules);
        self.rule(unknown).answer == Answer::Allow && !rules.any(closes)
    }

    /// What it says of one thing in one place. Nothing if only a rule about places would count, and there is none.
    fn answer(&self, need: &Need, deed: &Deed, named: bool, date: u64) -> Option<(Answer, Vec<String>)> {
        let button = &deed.button;
        let exactly = Button { anyhow: None, ..button.clone() };
        let answers = self.caller.layers.iter().filter_map(|l| in_layer(l, need, &exactly, named, date));
        let answers: Vec<&Rule> = answers.collect();
        let hides = deed.unread && need.what == Some(What::Unclear);
        let nevers = if hides { self.nevers(&need.spot, named, date) } else { Vec::new() };
        let said = answers.iter().map(|r| r.answer).max();
        let (answer, by) = match said {
            None | Some(Answer::Allow) if !nevers.is_empty() => (Answer::Ask, nevers),
            _ => {
                let by = answers.iter().filter(|r| Some(r.answer) == said).map(|r| r.id.clone());
                (said?, by.collect())
            }
        };
        if answer == Answer::Ask {
            let covers = |r: &&Rule, button: &Button| {
                let there = r.place.as_ref().is_none_or(|w| w.names(&need.spot) || w.is_any(&need.spot));
                r.what == need.what && there && r.presses(button) && self.lives(r, date)
            };
            let kept = self.caller.kept.iter().find(|r| covers(r, &exactly));
            if let Some(yes) = kept.or_else(|| self.said.iter().find(|r| covers(r, button))) {
                return Some((Answer::Allow, vec![yes.id.clone()]));
            }
        }
        Some((answer, by))
    }

    /// The rules that say never there to something that is done, or to a button by its name.
    fn nevers(&self, spot: &Where, named: bool, date: u64) -> Vec<String> {
        let mut by: Vec<String> = Vec::new();
        for layer in &self.caller.layers {
            let mut stops = |what: What, button: &Button| {
                let need = Need { what: Some(what), spot: spot.clone() };
                let rule = in_layer(layer, &need, button, named, date);
                by.extend(
                    rule.filter(|r| r.answer == Answer::Never && !by.contains(&r.id)).map(|r| r.id.clone()),
                );
            };
            DEEDS.iter().for_each(|what| stops(*what, &Button::default()));
            for rule in layer.rules.iter().filter(|r| r.answer == Answer::Never) {
                if let Some(name) = &rule.control {
                    let button = Button { names: vec![crate::table::named(name)], ..Button::default() };
                    stops(rule.what.unwrap_or(What::Unclear), &button);
                }
            }
        }
        by
    }

    /// Whether they said "always" to this very button, with all that is around it.
    pub(crate) fn knows(&self, deed: &Deed) -> bool {
        let button = Button { anyhow: None, ..deed.button.clone() };
        let spots = [Where::App(deed.app.clone())].into_iter();
        let spots: Vec<Where> = spots.chain(deed.sites.iter().cloned().map(Where::Site)).collect();
        let there =
            |r: &Rule| r.place.as_ref().is_some_and(|w| spots.iter().any(|s| w.names(s) || w.is_any(s)));
        let does = |r: &Rule| r.what.is_some_and(|what| deed.whats.contains(&what));
        let this = |r: &&Rule| r.exactly.is_some() && r.presses(&button) && there(r) && does(r);
        let date = (self.clock)();
        self.caller.kept.iter().chain(&self.said).filter(this).any(|r| self.lives(r, date))
            && self.rule_at(deed, date).answer == Answer::Allow
    }

    fn lives(&self, rule: &Rule, date: u64) -> bool {
        // Each call was lent one time, for one step with all its parts: showing a list, choosing, closing it.
        let another = |r: &Ruled| r.step > 0 && r.step != self.step;
        let spent = || self.log.iter().any(|r| another(r) && r.allowed && r.by.contains(&rule.id));
        rule.counts_at(date) && rule.times.is_none_or(|n| n > 0 && !spent())
    }

    /// The person agreed to it, for this call or for the whole job.
    pub(crate) fn agreed(&mut self, rule: Rule, for_job: bool) {
        if for_job {
            self.job.push(Rule { id: "job".into(), ..rule.clone() });
        }
        self.said.push(rule);
    }

    /// What they agreed to for the whole job in this call.
    pub(crate) fn for_job(&self) -> &[Rule] {
        &self.job
    }

    /// Notes which rules counted. That a page may be read is noted once, however often it is.
    pub(crate) fn note(&mut self, step: usize, by: &[String], allowed: bool) {
        // One that let it come forward and do the step let one step through.
        let mut ruled = Ruled { step, by: Vec::new(), allowed };
        by.iter().for_each(|id| {
            if !ruled.by.contains(id) {
                ruled.by.push(id.clone())
            }
        });
        if !by.is_empty() && (step > 0 || !self.log.contains(&ruled)) {
            self.log.push(ruled);
        }
    }

    /// Notes which rules let a window be read, and which didn't.
    pub(crate) fn read(&mut self, told: &Told) {
        self.note(0, &told.by, true);
        told.withheld.iter().for_each(|w| self.note(0, &w.ruling.by, false));
    }

    /// For how many steps each rule counted that came with the call: at least one, also if they only read by it.
    pub(crate) fn used(&self) -> BTreeMap<String, u64> {
        let theirs = || self.caller.layers.iter().flat_map(|l| &l.rules).chain(&self.caller.kept);
        let mut used: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for ruled in &self.log {
            for id in ruled.by.iter().filter(|id| theirs().any(|r| r.id == **id)) {
                let steps = used.entry(id.clone()).or_default();
                steps.extend((ruled.step > 0).then_some(ruled.step));
            }
        }
        used.into_iter().map(|(id, steps)| (id, steps.len().max(1) as u64)).collect()
    }
}

/// The rule of a layer that counts.
fn in_layer<'l>(layer: &'l Layer, need: &Need, button: &Button, named: bool, date: u64) -> Option<&'l Rule> {
    let strictest = |rules: &'l [Rule], fits: &dyn Fn(&Rule) -> bool| {
        // A rule for a button can leave out what it does: a person can't know what we call it. It says nothing of
        // being in its place.
        let about = |r: &Rule| match r.control {
            Some(_) => need.what.is_some() && (r.what.is_none() || r.what == need.what),
            None => r.what == need.what,
        };
        let lives = |r: &&Rule| about(r) && r.counts_at(date);
        rules.iter().filter(lives).filter(|r| fits(r)).max_by_key(|r| r.answer)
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

impl Where {
    /// Whether it means this place in particular.
    fn names(&self, spot: &Where) -> bool {
        match (self, spot) {
            (Where::Under(base), Where::Site(Site::Host(host))) => {
                host.strip_suffix(base.as_str()).is_some_and(|rest| rest.ends_with('.'))
            }
            // Some systems don't care about capitals in it, and none has two that differ in nothing else.
            (Where::App(one), Where::App(other)) => one.to_lowercase() == other.to_lowercase(),
            _ => self == spot,
        }
    }

    /// Whether it means this website on its usual port, and this is another port.
    fn on_port(&self, spot: &Where) -> bool {
        let Where::Site(Site::Host(host)) = spot else { return false };
        let bare = host.rsplit_once(':').filter(|(_, port)| !port.ends_with(']'));
        bare.is_some_and(|(name, _)| self.names(&Where::Site(Site::Host(name.to_owned()))))
    }

    /// Whether it means a website, and which one this is can't be told.
    fn may_be(&self, spot: &Where) -> bool {
        let untold = matches!(spot, Where::Site(site) if !matches!(site, Site::Host(_)));
        untold && matches!(self, Where::Site(_) | Where::Under(_))
    }

    /// Whether it means every place of this sort.
    fn is_any(&self, spot: &Where) -> bool {
        matches!(
            (self, spot),
            (Where::AnyApp, Where::App(_)) | (Where::AnySite, Where::Site(_) | Where::AnySite)
        )
    }
}

impl Rule {
    /// Whether it is for this button, or for no button in particular. A name alone is enough to ask or to say never,
    /// and not to allow it: whatever is filled in would be allowed as well.
    fn presses(&self, button: &Button) -> bool {
        let Some(control) = &self.control else { return true };
        let around = match &self.exactly {
            Some(all) => [&button.exactly, &button.anyhow].into_iter().flatten().any(|b| b == all),
            None => self.answer != Answer::Allow,
        };
        around && button.names.contains(&named(control))
    }
}

/// A button's name as rules compare it: as a person reads it, whatever is hidden in it and however wide its spaces are.
pub(crate) fn named(label: &str) -> String {
    plain(&readable(label).split_whitespace().collect::<Vec<_>>().join(" "))
}
