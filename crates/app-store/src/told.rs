//! What the plan of `fill` said it would do. Only that is done, and only where Apple still has what the plan saw, by its
//! id and word for word, also where that was nothing. Whatever else shows later, somebody else did meanwhile, and
//! nobody was asked about it.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::parts::TESTERS;
use crate::place::{Place, Placed};
use crate::plan::{Act, Change, Plan, Write};
use crate::stood::Stood;

/// How the upload of a file is called, before the file's name in the brief.
pub(crate) const UPLOAD: &str = "upload ";
/// How an answer about age is called, before Apple's name for the question.
pub(crate) const AGE: &str = "age rating ";
/// The same for what is said to App Review about its account.
pub(crate) const DEMO: &str = "review demo ";

/// What a change is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// That there is a version.
    Version,
    /// Which build the version has.
    Build,
    /// A picture or film for the app's library, where nobody sees it.
    File,
    /// Which pictures a place has, and in which order. `Plan::places` says it for the place as a whole.
    Picture,
    /// The legal statement about a build.
    Encryption,
    /// A statement about age.
    Age,
    /// Who gets the build.
    Testers,
    /// When the version goes out, and to whom.
    Release,
    /// Whether App Review signs in, and with what.
    Demo,
    /// Any other text or setting.
    Text,
}

/// By what the change is called. A language, a place and a question about age have names from Apple's lists, so none
/// of them can pass for another kind.
pub(crate) fn kind(change: &Change) -> Kind {
    match change.what.as_str() {
        "version" => Kind::Version,
        "build" => Kind::Build,
        "encryption" => Kind::Encryption,
        "release" | "release date" | "phased" => Kind::Release,
        what if what.starts_with(UPLOAD) => Kind::File,
        what if what.starts_with(TESTERS) => Kind::Testers,
        what if what.starts_with(AGE) => Kind::Age,
        what if what.starts_with(DEMO) => Kind::Demo,
        what if what.contains(": ") => Kind::Picture,
        _ => Kind::Text,
    }
}

/// The name of the group, as Apple has it.
pub(crate) fn group(change: &Change) -> &str {
    change.what.strip_prefix(TESTERS).unwrap_or(&change.what)
}

pub(crate) struct Told {
    /// By its name: whose it is, and what was there.
    changes: BTreeMap<String, (Option<String>, Value)>,
    /// What a new version has from the one before, and gets from the brief if Apple doesn't copy it.
    copied: BTreeSet<String>,
    /// What the version before had, when Apple is to make a new one from it.
    before: Vec<Stood>,
    /// Every place for pictures, also those that were as the brief says.
    places: BTreeMap<String, Place>,
    /// The pictures that this run has sent to a place or taken out, by the ids of their files and of their being there.
    sent: RefCell<BTreeSet<String>>,
}

impl Told {
    pub(crate) fn of(plan: &Plan) -> Told {
        let changes = plan.writes.iter().flat_map(|w| &w.changes).chain(&plan.later);
        Told {
            changes: changes.map(|c| (c.what.clone(), (c.of.clone(), c.have.clone()))).collect(),
            copied: plan.copied.clone(),
            before: plan.before.clone(),
            places: plan.places.iter().map(|p| (p.what.clone(), p.clone())).collect(),
            sent: RefCell::default(),
        }
    }

    /// Whether a version would be made from one that isn't any more what it was when the person was asked.
    pub(crate) fn starts_from_another(&self, now: &Plan) -> bool {
        now.writes.iter().any(Write::makes_the_version) && now.before != self.before
    }

    /// The first change of this write that wasn't in the plan, or that isn't any more what it was there.
    pub(crate) fn lacks<'w>(&self, write: &'w Write, now: &Plan) -> Option<&'w Change> {
        write.changes.iter().find(|change| match kind(change) {
            Kind::File => !self.changes.contains_key(&change.what),
            Kind::Picture => {
                let what = change.what.split(": ").next().unwrap_or("");
                let place = now.places.iter().find(|p| p.what == what);
                !place.is_some_and(|p| self.knows(p) && self.explains(what, &p.have) && self.may_go(p, write))
            }
            _ => match self.changes.get(&change.what) {
                // Apple makes these along with the version, and can copy less than the version before had.
                Some((None, was)) => !same(was, &change.have) && change.replaces(),
                Some((of, was)) => *of != change.of || !same(was, &change.have),
                None => !self.copied.contains(&change.what) || change.replaces(),
            },
        })
    }

    /// Whether this is the place that was planned, and not another of its name.
    fn knows(&self, now: &Place) -> bool {
        self.places.get(&now.what).is_some_and(|was| was.of.is_none() || was.of == now.of)
    }

    /// Whether what is in a place now is what was there, but for what this run did. A read can be older than that, so
    /// all of it may show or not.
    pub(crate) fn explains(&self, what: &str, now: &[Placed]) -> bool {
        let (Some(was), sent) = (self.places.get(what), self.sent.borrow()) else { return false };
        let there = |p: &Placed, all: &[Placed]| all.iter().any(|a| a.id == p.id);
        let mut now_ = now.iter().filter(|p| there(p, &was.have) || !sent.contains(&p.asset));
        if was.of.is_none() {
            // Copies, with ids of their own, and perhaps not all of them.
            let mut was = was.have.iter();
            return now_.all(|n| was.any(|w| w.asset == n.asset));
        }
        let was = was.have.iter().filter(|p| there(p, now) || !sent.contains(&p.id));
        now_.map(|p| &p.id).eq(was.map(|p| &p.id))
    }

    /// Whether a picture that is to be taken out was there when the plan was made.
    fn may_go(&self, now: &Place, write: &Write) -> bool {
        if !matches!(write.act, Act::Send { method: "DELETE", .. }) {
            return true;
        }
        let was = self.places.get(&now.what);
        let gone = |c: &Change| now.have.iter().find(|p| Some(&p.id) == c.of.as_ref());
        write.changes.iter().filter_map(gone).all(|p| {
            was.is_some_and(|w| w.have.iter().any(|h| h.id == p.id || w.of.is_none() && h.asset == p.asset))
        })
    }

    /// Remembers what is about to be done to a place.
    pub(crate) fn sends(&self, write: &Write) {
        let pictures = write.changes.iter().filter(|c| kind(c) == Kind::Picture);
        self.sent.borrow_mut().extend(pictures.filter_map(|c| c.of.clone()));
    }
}

/// Word for word, except that nothing and an empty text are the same.
fn same(was: &Value, now: &Value) -> bool {
    let empty = |v: &Value| v.is_null() || v == "";
    was == now || empty(was) && empty(now)
}

/// Everything that isn't empty at Apple and will be different, by its name, word for word.
pub(crate) fn replaced(plan: &Plan) -> Vec<(String, Value)> {
    let changes = plan.writes.iter().flat_map(|w| &w.changes).chain(&plan.later);
    let values = changes.filter(|c| c.replaces() && ![Kind::Testers, Kind::Picture].contains(&kind(c)));
    // A secret has one use, and a file isn't it.
    let was = |c: &Change| if c.is_secret() { json!("not kept") } else { c.have.clone() };
    let places = plan.places.iter().filter(|p| p.gone() > 0 || p.mixed());
    values.map(|c| (c.what.clone(), was(c))).chain(places.map(|p| (p.what.clone(), p.shown()))).collect()
}
