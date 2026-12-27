//! What needs the person's yes, and how they are asked. A command reads everything first and asks once, before its
//! first write, for all that it will do. The yes counts once: nothing that goes to Apple is allowed for a job or for
//! good.
//!
//! An agent writes the brief, so none of its words get into a question as if this tool or Apple said them. What stands
//! there is this tool's own words, numbers, codes that passed a strict check, and names as Apple has them, in quotes.

use serde_json::Value;

use crate::brief::{Brief, Countries, Project};
use crate::look::id;
use crate::plan::{Change, Plan};
use crate::trouble::Trouble;
use crate::words::{Quotes, Say, line, list, numbered, question};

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

/// The beginning of a question, with the app as Apple names it: a brief can name any app that the key reaches, and the
/// person knows theirs by name.
pub(crate) fn about(app: &Value, quotes: &Quotes, begin: impl Fn(&str) -> String) -> (String, Vec<Say>) {
    let of = |name: &str| app["attributes"][name].as_str().unwrap_or("?");
    quotes.about_app(of("name"), of("bundleId"), begin)
}

/// The longest bundle ID that is shown without Apple knowing it.
const UNKNOWN: usize = 60;

/// What `build` asks. `app` is what Apple has under the brief's bundle ID.
pub(crate) fn build(
    app: Option<&Value>,
    brief: &Brief,
    project: &Project,
    quotes: &Quotes,
) -> Result<Vec<String>, Trouble> {
    let (with, but) = match project.signing.as_str() {
        "cloud" => (
            " and your App Store key",
            "Xcode may add a certificate to your account, and the project's own scripts can read the key while it \
             builds.",
        ),
        "local" => {
            (" and the certificate of this Mac", "The project's own scripts run on this Mac while it builds.")
        }
        _ => (", unsigned", "The project's own scripts run on this Mac while it builds."),
    };
    let number = brief.release.build.as_deref().unwrap_or("");
    let begin = |app: &str| format!("Build {app} {} build {number} with Xcode{with}?", brief.release.version);
    if let Some(app) = app {
        let (about, mut said) = about(app, quotes, begin);
        said.push(line(but));
        return Ok(question(&about, &said));
    }
    let bundle = &brief.app.bundle_id;
    if bundle.len() > UNKNOWN {
        return Err(Trouble::Person(format!(
            "Apple has no app with this bundle ID, and it is longer than {UNKNOWN} characters, so the person isn't \
             asked about it. They can make the app at App Store Connect first, or run this themselves"
        )));
    }
    // Nobody has confirmed the ID, so it stands by itself.
    let itself = format!("The brief calls it {}.", quotes.shown(bundle));
    Ok(numbered(&begin("an app that isn't at Apple yet,"), &[but.to_owned(), itself]))
}

/// What `store` asks: every change. Prices and countries are codes that passed their check.
/// What reaches people comes first, then what they state.
pub(crate) fn store(app: &Value, brief: &Brief, plan: &Plan, when: &str, quotes: &Quotes) -> Vec<String> {
    let changes: Vec<&Change> = plan.writes.iter().flat_map(|w| &w.changes).collect();
    let countries = |to: bool| -> Vec<String> {
        let to = changes.iter().filter(|c| c.want == Value::Bool(to));
        to.filter_map(|c| Some(c.what.strip_prefix("country ")?.to_owned())).collect()
    };
    let (about, mut said) = about(app, quotes, |app| format!("Change the store page of {app}?"));
    said.push(line(when));
    let mut stated = Vec::new();
    for change in &changes {
        match change.what.as_str() {
            "price" => {
                let have = change.have.as_str().unwrap_or("none");
                let base = change.want.as_str().and_then(|w| w.split(',').next()).unwrap_or_default();
                said.push(line(format!("The price: {have} becomes {base}, and elsewhere what matches.")));
            }
            "content rights" => {
                let does = |v: &Value, yes, no, neither| match v.as_str() {
                    Some("USES_THIRD_PARTY_CONTENT") => yes,
                    Some("DOES_NOT_USE_THIRD_PARTY_CONTENT") => no,
                    _ => neither,
                };
                stated.push(line(format!(
                    "You state that it {} content of others, until now {}.",
                    does(&change.want, "uses", "doesn't use", "?"),
                    does(&change.have, "that it does", "that it doesn't", "nothing")
                )));
            }
            "countries Apple adds later" => {
                let to = if change.want == Value::Bool(true) { "It goes" } else { "It doesn't go" };
                said.push(line(format!("{to} to countries that Apple adds later.")));
            }
            "countries" => {
                let store = brief.store.as_ref();
                said.extend(match store.and_then(|s| s.countries.as_ref()) {
                    Some(Countries::These(these)) => list("It is offered only in", these.clone()),
                    _ => list(
                        "It is offered everywhere but in",
                        store.map(|s| s.except.clone()).unwrap_or_default(),
                    )
                    .or(Some(line("It is offered everywhere."))),
                });
            }
            _ => {}
        }
    }
    said.extend(list("Newly offered in", countries(true)));
    said.extend(list("No longer offered in", countries(false)));
    said.extend(stated);
    question(&about, &said)
}

/// Where the person can look at it themselves.
pub(crate) fn website(app: &Value) -> String {
    format!("appstoreconnect.apple.com/apps/{}", id(app))
}
