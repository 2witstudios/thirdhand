//! What needs the person's yes, and how they are asked. A command reads everything first and asks once, before its
//! first write, for all that it will do. The yes counts once: nothing that goes to Apple is allowed for a job or for
//! good.
//!
//! An agent writes the brief, so none of its words get into a question. What stands there is this tool's own words,
//! numbers, codes that passed a strict check, and names as Apple has them, in quotes.

use serde_json::Value;

use crate::brief::{Brief, Countries};
use crate::look::id;
use crate::plan::{Change, Plan};
use crate::told::{Kind, kind};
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

/// The app, the version and the build, as this tool names them on the command line.
pub(crate) fn name(brief: &Brief) -> String {
    let build = brief.release.build.as_ref().map(|b| format!(" build {b}")).unwrap_or_default();
    format!("{} {}{build}", brief.app.bundle_id, brief.release.version)
}

/// The app as Apple names it: a brief can name any app that the key reaches, and the person knows theirs by name.
pub(crate) fn app_name(app: &Value) -> String {
    let about = |name: &str| app["attributes"][name].as_str().unwrap_or("?");
    format!("{} ({})", shown(about("name")), about("bundleId"))
}

/// A name that somebody chose, as it is shown. A sign that nobody would see, or that would end the quotes, is written
/// out: no two names look alike because of one, and no name goes on as if it were this tool's words.
pub(crate) fn shown(name: &str) -> String {
    let sign = |c: char| {
        let unseen = c != ' ' && (c.is_whitespace() || asking::flat(&c.to_string()) == " ");
        if unseen || "\"“”„‟«»＂".contains(c) {
            format!("<U+{:04X}>", u32::from(c))
        } else {
            c.to_string()
        }
    };
    format!("\"{}\"", name.chars().map(sign).collect::<String>())
}

/// One question: what it is about, then whole sentences. A chat shows only so many characters, so what doesn't fit
/// comes in parts, all of them asked before anything is done. Nothing is cut short.
pub(crate) fn question(about: &str, said: &[String]) -> Vec<String> {
    let whole = format!("{about} {}", said.join(" "));
    let fits = |text: &str| text.chars().count() <= asking::LONGEST_QUESTION;
    if fits(&whole) {
        return vec![whole.trim_end().to_owned()];
    }
    let mut parts: Vec<String> = Vec::new();
    for sentence in said {
        let longer = parts
            .last()
            .map(|p| format!("{p} {sentence}"))
            .filter(|p| fits(&format!("{about} (1 of 9) {p}")));
        match (longer, parts.last_mut()) {
            (Some(longer), Some(part)) => *part = longer,
            _ => parts.push(sentence.clone()),
        }
    }
    let all = parts.len();
    parts.iter().enumerate().map(|(n, part)| format!("{about} ({} of {all}) {part}", n + 1)).collect()
}

/// What `fill` asks: everything that its plan replaces, sends, states and hands out.
pub(crate) fn fill(app: &Value, brief: &Brief, plan: &Plan) -> Vec<String> {
    let release = &brief.release;
    let build = release.build.as_deref().unwrap_or("");
    let count = |n: usize, one: &str, more: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {more}")),
    };
    let and = |all: Vec<Option<String>>| all.into_iter().flatten().collect::<Vec<_>>().join(" and ");
    let changes: Vec<&Change> = plan.writes.iter().flat_map(|w| &w.changes).chain(&plan.later).collect();
    let of = |k: Kind| changes.iter().copied().filter(move |c| kind(c) == k);
    let (replaced, new): (Vec<&Change>, Vec<&Change>) = of(Kind::Value).partition(|c| c.replaces());

    let mut said = Vec::new();
    if of(Kind::Version).next().is_some() {
        said.push("Apple makes this version, with the texts of the one before.".to_owned());
    }
    let gone: usize = plan.slots.iter().map(|s| gone(s).0).sum();
    let mixed = plan.slots.iter().filter(|s| self::gone(s).1).count();
    let texts = count(replaced.len(), "text or setting", "texts and settings");
    let pictures = count(gone, "picture", "pictures");
    let orders = count(mixed, "order of pictures", "orders of pictures");
    if texts.is_some() || pictures.is_some() || orders.is_some() {
        let all = and(vec![texts, pictures, orders]);
        said.push(format!("Replace {all}. What goes is kept on this computer first."));
    }
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let added = |s: &Change| list(&s.want).iter().filter(|p| !list(&s.have).contains(p)).count();
    let added = count(plan.slots.iter().map(added).sum(), "picture", "pictures");
    let empty = count(new.len(), "empty place", "empty places").map(|e| format!("Fill {e}"));
    match (empty, added) {
        (Some(empty), Some(added)) => said.push(format!("{empty} and add {added}.")),
        (Some(empty), None) => said.push(format!("{empty}.")),
        (None, Some(added)) => said.push(format!("Add {added}.")),
        (None, None) => {}
    }
    if changes.iter().any(|c| c.is_secret() && c.want != "") {
        said.push("Give App Review the demo account.".to_owned());
    }
    for change in of(Kind::Encryption) {
        let uses = if change.want == Value::Bool(false) { "no encryption" } else { "encryption" };
        said.push(format!(
            "Tell Apple that build {build} uses {uses} that needs export papers: a legal statement, for good."
        ));
    }
    for change in of(Kind::Testers) {
        said.push(format!(
            "Give build {build} to TestFlight group {}: its testers get it at once.",
            shown(crate::told::group(change))
        ));
    }
    let about = format!("Fill in {} {} for {}?", app_name(app), release.version, brief.app.platform);
    question(&about, &said)
}

/// What `store` asks: every change. Prices and countries are codes that passed their check.
pub(crate) fn store(app: &Value, brief: &Brief, plan: &Plan, when: &str) -> Vec<String> {
    let changes: Vec<&Change> = plan.writes.iter().flat_map(|w| &w.changes).collect();
    let text = |v: &Value| v.as_str().unwrap_or("none").to_owned();
    let countries = |to: bool| -> Vec<String> {
        let to = changes.iter().filter(|c| c.want == Value::Bool(to));
        to.filter_map(|c| Some(c.what.strip_prefix("country ")?.to_owned())).collect()
    };
    let (new, gone) = (countries(true), countries(false));
    let mut said = Vec::new();
    for change in &changes {
        match change.what.as_str() {
            "price" => {
                let (have, want) = (text(&change.have), text(&change.want));
                let base = want.split(',').next().unwrap_or_default();
                said.push(format!("The price goes from {have} to {base}, and elsewhere to what matches."));
            }
            "content rights" => {
                let uses = if change.want == "USES_THIRD_PARTY_CONTENT" { "uses" } else { "doesn't use" };
                said.push(format!("You state that it {uses} content of others."));
            }
            "countries Apple adds later" => {
                let to = if change.want == Value::Bool(true) { "It goes" } else { "It doesn't go" };
                said.push(format!("{to} to countries that Apple adds later."));
            }
            _ => {}
        }
    }
    let at_first = changes.iter().any(|c| c.what == "countries");
    if at_first || new.len() + gone.len() > LISTED {
        let store = brief.store.as_ref();
        let (only, codes) = match store.and_then(|s| s.countries.as_ref()) {
            Some(Countries::These(list)) => ("only in", list.clone()),
            _ => ("everywhere", store.map(|s| s.except.clone()).unwrap_or_default()),
        };
        let but = if only == "everywhere" && !codes.is_empty() { " but in" } else { "" };
        said.extend(listed(&format!("Then it is offered {only}{but}"), &codes));
        if !at_first {
            said.push(format!("That changes {} countries.", new.len() + gone.len()));
        }
    } else {
        for (which, codes) in [("Newly offered in", new), ("No longer offered in", gone)] {
            if !codes.is_empty() {
                said.extend(listed(which, &codes));
            }
        }
    }
    said.push(when.to_owned());
    question(&format!("Change the store page of {}?", app_name(app)), &said)
}

/// In as many sentences as it takes: none may be longer than a question.
fn listed(what: &str, codes: &[String]) -> Vec<String> {
    if codes.is_empty() {
        return vec![format!("{what}.")];
    }
    let some = codes.chunks(30).enumerate();
    some.map(|(n, codes)| format!("{}{what} {}.", if n == 0 { "" } else { "And: " }, codes.join(", ")))
        .collect()
}

/// More countries than this are told by what the brief says of all of them.
const LISTED: usize = 20;

/// How many pictures of a place go, and whether those that stay change their order.
fn gone(slot: &Change) -> (usize, bool) {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let (have, want) = (list(&slot.have), list(&slot.want));
    let stay: Vec<&Value> = have.iter().filter(|p| want.contains(p)).collect();
    let then: Vec<&Value> = want.iter().filter(|p| have.contains(p)).collect();
    (have.len() - stay.len(), stay != then)
}

/// Where the person can look at it themselves.
pub(crate) fn website(app: &Value) -> String {
    format!("appstoreconnect.apple.com/apps/{}", id(app))
}
