//! What needs the person's yes, and what they are asked. Every question names the app and what a yes does, and where
//! there is one the version and the build. It counts once: nothing that goes to Apple is allowed for a job or for good.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::brief::Brief;
use crate::kept::{self, Kept};
use crate::parts::TESTERS;
use crate::plan::{Act, Change, Write};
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

/// A name that somebody chose, as it is shown: a sign nobody would see is written out, so that no two names look alike
/// because of one.
pub(crate) fn shown(name: &str) -> String {
    let sign = |c: char| {
        let unseen = c != ' ' && (c.is_whitespace() || asking::flat(&c.to_string()) == " ");
        if unseen { format!("<U+{:04X}>", u32::from(c)) } else { c.to_string() }
    };
    format!("\"{}\"", name.chars().map(sign).collect::<String>())
}

/// The first of them, and how many more there are.
pub(crate) fn some(names: &[String]) -> String {
    let (first, more) = names.split_at(names.len().min(3));
    let more = if more.is_empty() { String::new() } else { format!(" and {} more", more.len()) };
    format!("{}{more}", first.join(", "))
}

/// What to ask about these writes of `fill`: those that reach people, can't be taken back, or replace what somebody
/// else did, now or `later`. Each question comes with the changes that a yes to it covers. An app this tool never
/// worked on is asked about too: a brief can name any app the key reaches. `fresh`: this run made the version, so what
/// is in it is Apple's copy of the last one.
pub(crate) fn about<'w>(
    brief: &Brief,
    writes: &[&'w Write],
    later: &'w [Change],
    kept: &Kept<'_>,
    fresh: bool,
) -> BTreeMap<String, Vec<&'w Change>> {
    let mut all = BTreeMap::<String, Vec<&'w Change>>::new();
    let mut replacing = Vec::new();
    let name = name(brief);
    for write in writes {
        let (Act::Send { path, .. }, Some(change)) = (&write.act, write.changes.first()) else { continue };
        if path.starts_with("/v1/betaGroups/") {
            let group = shown(change.what.strip_prefix(TESTERS).unwrap_or(&change.what));
            let ask = format!("Give {name} to the testers in TestFlight group {group}? They get it at once.");
            all.entry(ask).or_default().extend(&write.changes);
        } else if path.starts_with("/v1/builds/") {
            let uses = if change.want == Value::Bool(false) { "no encryption" } else { "encryption" };
            let ask = format!(
                "Tell Apple that {name} uses {uses} that needs export papers? This is a legal statement, and it \
                 can't be changed for this build."
            );
            all.entry(ask).or_default().extend(&write.changes);
        } else if !fresh {
            replacing.extend(kept.foreign(write));
        }
    }
    // Pictures go only when the new ones are ready. The person hears of them before anything is replaced.
    let picture = |c: &Change| c.what.contains(": placement ");
    replacing.extend(later.iter().filter(|c| !fresh && picture(c) && kept.is_foreign(c)));
    if replacing.iter().any(|c| !kept::from_apple(c)) {
        let count = |n: usize, one: &str, more: &str| match n {
            0 => None,
            1 => Some(format!("1 {one}")),
            n => Some(format!("{n} {more}")),
        };
        let pictures = replacing.iter().filter(|c| picture(c)).count();
        let texts = replacing.len() - pictures;
        let both =
            [count(texts, "text or setting", "texts and settings"), count(pictures, "picture", "pictures")];
        let ask = format!(
            "Replace {} in {} {}, which this tool didn't put there? They are kept in a file beside the brief, so \
             that they can be put back.",
            both.into_iter().flatten().collect::<Vec<_>>().join(" and "),
            brief.app.bundle_id,
            brief.release.version
        );
        all.insert(ask, replacing);
    } else if !kept.knows_app() && writes.iter().any(|w| kept::fills(w)) {
        let ask = format!(
            "Fill in {name} for {} on App Store Connect? This tool hasn't filled in this app from here before. \
             Nobody outside sees it before App Review.",
            brief.app.platform
        );
        all.insert(ask, Vec::new());
    }
    all
}
