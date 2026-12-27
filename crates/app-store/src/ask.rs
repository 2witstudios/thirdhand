//! What `fill` asks: all that its plan does. Ordinary texts and pictures are counted. What the person states, gives away
//! or lets out is named one by one, with what was there before.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::brief::Brief;
use crate::parts::OPEN;
use crate::person::about;
use crate::plan::{Change, Plan};
use crate::told::{self, AGE, DEMO, Kind, group, kind};
use crate::words::{Say, line, list, named, pieces, question, words};

pub(crate) fn fill(app: &Value, brief: &Brief, plan: &Plan) -> Vec<String> {
    let release = &brief.release;
    let build = release.build.as_deref().unwrap_or("");
    let changes: Vec<&Change> = plan.writes.iter().flat_map(|w| &w.changes).chain(&plan.later).collect();
    let of = |k: Kind| -> Vec<&Change> { changes.iter().copied().filter(|c| kind(c) == k).collect() };
    let new = !of(Kind::Version).is_empty();

    let (about, mut said) =
        about(app, |app| format!("Fill in {app} {} for {}?", release.version, brief.app.platform));
    if new {
        said.push(line("Apple makes this version, with the texts of the one before."));
    }
    said.extend(list("The store page gets another language:", plan.languages.iter().cloned().collect()));
    let (replaced, empty): (Vec<&Change>, Vec<&Change>) = of(Kind::Text)
        .into_iter()
        .filter(|c| language(c, brief).is_none_or(|code| !plan.languages.contains(code)))
        .partition(|c| c.replaces());
    said.extend(texts("Replace", &replaced, brief));
    let sum = |count: fn(&crate::place::Place) -> usize| plan.places.iter().map(count).sum::<usize>();
    let (gone, added, mixed) = (sum(|p| p.gone()), sum(|p| p.come()), sum(|p| usize::from(p.mixed())));
    said.extend(count(gone, "picture", "pictures").map(|n| line(format!("Replace {n}."))));
    said.extend(
        count(mixed, "order of pictures", "orders of pictures").map(|n| line(format!("Replace {n}."))),
    );
    if !told::replaced(plan).is_empty() {
        said.push(line("What goes is kept on this computer first."));
        // Nothing gives a password back, and a secret isn't written down.
        if of(Kind::Demo).iter().any(|c| c.is_secret() && c.replaces()) {
            said.push(line("The old demo account can't be kept."));
        }
    }
    said.extend(texts("Fill", &empty, brief));
    said.extend(count(added, "picture", "pictures").map(|n| line(format!("Add {n}."))));
    for change in of(Kind::Build) {
        let place = if change.replaces() {
            format!("in place of build {}", coded(&change.have))
        } else {
            "into the version".to_owned()
        };
        said.push(line(format!("Put build {build} {place}.")));
    }
    said.extend(demo(&of(Kind::Demo), new, brief));
    said.extend(ages(&of(Kind::Age)));
    for change in of(Kind::Encryption) {
        let uses = if change.want == Value::Bool(false) { "no encryption" } else { "encryption" };
        said.push(line(format!(
            "Tell Apple that build {build} uses {uses} that needs export papers: a legal statement, for good, and the \
             first about this build."
        )));
    }
    said.extend(of(Kind::Release).into_iter().map(goes_out));
    for change in of(Kind::Testers) {
        let who = if change.have == OPEN { "testers and anyone with its public link" } else { "testers" };
        said.extend(named(group(change), "The group:", |name| {
            format!("Give build {build} to TestFlight group {name}: its {who} get it at once.")
        }));
    }
    question(&about, &said)
}

fn count(n: usize, one: &str, more: &str) -> Option<String> {
    match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {more}")),
    }
}

/// The language that a text is in.
fn language<'c>(change: &'c Change, brief: &Brief) -> Option<&'c str> {
    let (code, _) = change.what.split_once(' ')?;
    brief.language.contains_key(code).then_some(code)
}

/// The most that is said to name them.
const NAMES: usize = 110;

/// How many, and which: each by its name if that isn't too much to read, and otherwise by its language.
fn texts(does: &str, all: &[&Change], brief: &Brief) -> Option<Say> {
    let (one, more) = match does {
        "Fill" => ("empty text or setting", "empty texts and settings"),
        _ => ("text or setting", "texts and settings"),
    };
    let n = count(all.len(), one, more)?;
    let mut names: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for change in all {
        let code = language(change, brief);
        let name = code.map_or(change.what.as_str(), |c| change.what[c.len()..].trim());
        names.entry(words(name)).or_default().extend(code);
    }
    let name = |(name, codes): (&String, &Vec<&str>)| match codes[..] {
        [] => name.clone(),
        _ => format!("{name} ({})", codes.join(", ")),
    };
    let names: Vec<String> = names.iter().map(name).collect();
    if names.join(", ").len() <= NAMES {
        return list(format!("{does} {n}:"), names);
    }
    let codes: BTreeSet<String> = all.iter().filter_map(|c| language(c, brief)).map(str::to_owned).collect();
    list(format!("{does} {n}, in"), codes.into_iter().collect()).or(Some(line(format!("{does} {n}."))))
}

/// What App Review is told about signing in, and what it gets for that.
fn demo(changes: &[&Change], new: bool, brief: &Brief) -> Vec<Say> {
    let mut said = Vec::new();
    let has = brief.review.as_ref().is_some_and(|r| r.demo_secrets.is_some());
    let secret = || changes.iter().filter(|c| c.is_secret());
    if has && (new || secret().next().is_some()) {
        said.push(line("Give App Review the demo account."));
    } else if secret().any(|c| c.replaces()) {
        said.push(line("Take the demo account away from App Review."));
    }
    if let Some(change) = changes.iter().find(|c| c.what == format!("{DEMO}needed")) {
        let does = if change.want == Value::Bool(true) { "asks" } else { "doesn't ask" };
        said.push(line(format!("Tell App Review that the app {does} to sign in.")));
    }
    said
}

/// The answers about age, together with those that change in the same way.
fn ages(changes: &[&Change]) -> Vec<Say> {
    let mut ways: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for change in changes {
        let name = words(change.what.strip_prefix(AGE).unwrap_or(&change.what));
        ways.entry((coded(&change.want), until(change))).or_default().push(name);
    }
    let way = |((want, until), names): (&(String, String), &Vec<String>)| {
        let what = format!("You state about age {want}{until} for");
        if what.chars().count() <= 80 {
            return vec![Say::List(what, names.clone())];
        }
        // Few answers are free text, and each of those is one of a kind.
        let mut said = vec![Say::List("You state another answer about age for".to_owned(), names.clone())];
        let texts = changes.iter().filter(|c| coded(&c.want) == *want);
        for change in texts {
            said.push(Say::List("It is".to_owned(), free(&change.want)));
            said.push(Say::List("Until now".to_owned(), free(&change.have)));
        }
        said
    };
    ways.iter().flat_map(way).collect()
}

/// What there was before, if there was something.
fn until(change: &Change) -> String {
    if change.replaces() { format!(", until now {},", coded(&change.have)) } else { String::new() }
}

fn goes_out(change: &Change) -> Say {
    let want = format!("{}{}", coded(&change.want), until(change).trim_end_matches(','));
    line(match change.what.as_str() {
        "phased" if change.want == Value::Bool(true) => crate::whole::IN_STEPS.to_owned(),
        "phased" => "No longer phased: the update goes to everyone at once.".to_owned(),
        "release date" => format!("Not before {want}."),
        _ => format!("How it goes out: {want}."),
    })
}

/// An answer or a code of Apple's. Anything else is somebody's text, and stands in quotes.
fn coded(value: &Value) -> String {
    let code = |s: &str| {
        s.len() <= 40
            && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b"_-:.+".contains(&b))
    };
    match value {
        Value::Null => "nothing".to_owned(),
        Value::Bool(true) => "yes".to_owned(),
        Value::Bool(false) => "no".to_owned(),
        Value::String(s) if s.is_empty() => "nothing".to_owned(),
        Value::String(s) if code(s) => s.clone(),
        other => free(other).join(" "),
    }
}

fn free(value: &Value) -> Vec<String> {
    match value {
        Value::Null => vec!["nothing".to_owned()],
        Value::String(s) if s.is_empty() => vec!["nothing".to_owned()],
        Value::String(s) => pieces(s),
        other => pieces(&other.to_string()),
    }
}
