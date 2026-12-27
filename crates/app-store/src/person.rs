//! What needs the person's yes, and what they are asked. Every question names the app and what a yes does, and where
//! there is one the version and the build. It counts once: nothing that goes to Apple is allowed for a job or for good.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::brief::Brief;
use crate::kept::Kept;
use crate::plan::{Act, Write};
use crate::trouble::Trouble;

/// Someone who can put questions to the person.
pub trait Person {
    /// Puts these to them, one after the other. Comes back well only when every one has their yes.
    fn agrees(&self, questions: &[String]) -> Result<(), Trouble>;
}

/// What a step that needs a yes goes by.
#[derive(Clone, Copy)]
pub(crate) enum Yes<'a> {
    /// The code that this tool gave for exactly this, if any. It shows what is meant, not who meant it.
    Code(Option<&'a str>),
    /// The person themselves. No code is given or taken.
    Person(&'a dyn Person),
}

impl<'a> Yes<'a> {
    pub(crate) fn person(self) -> Option<&'a dyn Person> {
        match self {
            Yes::Person(person) => Some(person),
            Yes::Code(_) => None,
        }
    }
}

/// The app, the version and the build, as they are named in every question.
pub(crate) fn name(brief: &Brief) -> String {
    let build = brief.release.build.as_ref().map(|b| format!(" build {b}")).unwrap_or_default();
    format!("{} {}{build}", brief.app.bundle_id, brief.release.version)
}

/// What to ask about these writes of `fill`: those that reach people, can't be taken back, or replace what somebody
/// else did. Each question comes with the writes that a yes to it covers. `fresh`: this run made the version, so what
/// is in it is Apple's copy of the last one.
pub(crate) fn about<'w>(
    brief: &Brief,
    writes: &[&'w Write],
    kept: &Kept,
    fresh: bool,
) -> BTreeMap<String, Vec<&'w Write>> {
    let mut all = BTreeMap::<String, Vec<&'w Write>>::new();
    let (mut replacing, mut texts, mut pictures) = (Vec::new(), 0, 0);
    let name = name(brief);
    for write in writes {
        let (Act::Send { method, path, .. }, Some(change)) = (&write.act, write.changes.first()) else {
            continue;
        };
        let foreign = if fresh { 0 } else { kept.foreign(write).len() };
        if path.starts_with("/v1/betaGroups/") {
            let group = change.what.trim_start_matches("TestFlight group ");
            let ask =
                format!("Give {name} to the testers in TestFlight group \"{group}\"? They get it at once.");
            all.entry(ask).or_default().push(write);
        } else if path.starts_with("/v1/builds/") {
            let uses = if change.want == Value::Bool(false) { "no encryption" } else { "encryption" };
            let ask = format!(
                "Tell Apple that {name} uses {uses} that needs export papers? This is a legal statement, and it \
                 can't be changed for this build."
            );
            all.entry(ask).or_default().push(write);
        } else if foreign > 0 {
            let place = *method == "DELETE" && path.starts_with("/v1/appAssetLibraryPlacements/");
            *(if place { &mut pictures } else { &mut texts }) += foreign;
            replacing.push(*write);
        }
    }
    if !replacing.is_empty() {
        let count = |n: usize, one: &str, more: &str| match n {
            0 => None,
            1 => Some(format!("1 {one}")),
            n => Some(format!("{n} {more}")),
        };
        let both =
            [count(texts, "text or setting", "texts and settings"), count(pictures, "picture", "pictures")];
        let ask = format!(
            "Replace {} in {} {}, which this tool didn't put there? They are kept in {} beside the brief, so that \
             they can be put back.",
            both.into_iter().flatten().collect::<Vec<_>>().join(" and "),
            brief.app.bundle_id,
            brief.release.version,
            kept.name()
        );
        all.insert(ask, replacing);
    }
    all
}
