//! What the plan of `fill` said it would do. Only that is done: whatever Apple shows later that wasn't in it, somebody
//! else did meanwhile, and nobody was asked about it.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::parts::TESTERS;
use crate::plan::{Act, Change, Plan, Write};

/// How the upload of a file is called, before the file's name in the brief.
pub(crate) const UPLOAD: &str = "upload ";

/// What a change is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// That there is a version.
    Version,
    /// A picture or film for the app's library, where nobody sees it.
    File,
    /// Which pictures a place has, and in which order. `Plan::slots` says it for the place as a whole.
    Picture,
    /// The legal statement about a build.
    Encryption,
    /// Who gets the build.
    Testers,
    /// A text, a setting or an answer.
    Value,
}

/// By what the change is called. A language, a place and a question about age have names from Apple's lists, so none
/// of them can pass for another kind.
pub(crate) fn kind(change: &Change) -> Kind {
    match change.what.as_str() {
        "version" => Kind::Version,
        "encryption" => Kind::Encryption,
        what if what.starts_with(UPLOAD) => Kind::File,
        what if what.starts_with(TESTERS) => Kind::Testers,
        what if what.contains(": ") => Kind::Picture,
        _ => Kind::Value,
    }
}

/// The name of the group, as Apple has it.
pub(crate) fn group(change: &Change) -> &str {
    change.what.strip_prefix(TESTERS).unwrap_or(&change.what)
}

/// The place that a change of a picture is in.
fn slot(what: &str) -> &str {
    what.split(": ").next().unwrap_or("")
}

pub(crate) struct Told {
    /// What would be replaced, word for word.
    values: BTreeSet<String>,
    /// What was in each place that would change.
    slots: BTreeMap<String, Vec<Value>>,
    /// All the rest, by its name.
    names: BTreeSet<String>,
}

impl Told {
    pub(crate) fn of(plan: &Plan) -> Told {
        let changes = || plan.writes.iter().flat_map(|w| &w.changes).chain(&plan.later);
        let list = |s: &Change| (s.what.clone(), s.have.as_array().cloned().unwrap_or_default());
        Told {
            values: changes().filter(|c| kind(c) == Kind::Value).map(now).collect(),
            slots: plan.slots.iter().map(list).collect(),
            names: changes().map(|c| c.what.clone()).collect(),
        }
    }

    /// The first change of this write that wasn't in the plan. Filling an empty place with what the brief has
    /// needs no second plan: Apple can copy less from the version before than it had.
    pub(crate) fn lacks<'w>(&self, write: &'w Write) -> Option<&'w Change> {
        write.changes.iter().find(|change| match kind(change) {
            Kind::Value => change.replaces() && !self.values.contains(&now(change)),
            // Adding one takes nothing away.
            Kind::Picture if !change.replaces() => false,
            Kind::Picture => self.slots.get(slot(&change.what)).is_none_or(|was| {
                matches!(write.act, Act::Send { method: "DELETE", .. }) && !was.contains(&change.have)
            }),
            Kind::Version | Kind::File | Kind::Encryption | Kind::Testers => {
                !self.names.contains(&change.what)
            }
        })
    }
}

fn now(change: &Change) -> String {
    json!([change.what, change.have]).to_string()
}

/// Everything that isn't empty at Apple and will be different.
pub(crate) fn replaced(plan: &Plan) -> Vec<&Change> {
    let changes = plan.writes.iter().flat_map(|w| &w.changes).chain(&plan.later);
    let slots = plan.slots.iter().filter(|s| s.have.as_array().is_some_and(|have| !have.is_empty()));
    changes.filter(|c| kind(c) == Kind::Value && c.replaces()).chain(slots).collect()
}
