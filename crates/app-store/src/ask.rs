//! What `fill` asks: all that its plan does. Ordinary texts and pictures are counted. What the person states, gives away
//! or lets out is named one by one, with what was there before.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::asked::{Asked, Say, Text, each, line, list};
use crate::brief::Brief;
use crate::lists::listed;
use crate::look::Ready;
use crate::moment::moment;
use crate::parts::OPEN;
use crate::person::about;
use crate::phrase;
use crate::plan::{Change, Plan};
use crate::told::{self, AGE, DEMO, Kind, group, kind};
use crate::whole::IN_STEPS;
use crate::words::{ENDS, Quotes, words};

/// What reaches people comes first, then what the person states to Apple, then what is replaced or taken out, and last
/// what only fills empty places: nobody reads the seventh part as they read the first.
pub(crate) fn fill(app: &Value, ready: &Ready, plan: &Plan, quotes: &Quotes) -> Asked {
    let brief = &ready.brief;
    let file = ready.source.0.file_name().unwrap_or_default().to_string_lossy();
    let quoted = (quotes, quotes.shown(&file));
    let release = &brief.release;
    let build = release.build.as_deref().unwrap_or("");
    let changes: Vec<&Change> = plan.changes().collect();
    let of = |k: Kind| -> Vec<&Change> { changes.iter().copied().filter(|c| kind(c) == k).collect() };
    let new = !of(Kind::Version).is_empty();
    let (about, mut said) = about(app, quotes, |app| {
        format!("Fill in {app} {} for {}?", release.version, phrase::platform(&brief.app.platform))
    });

    said.extend(goes_out(&of(Kind::Release), quotes));
    let (open, closed): (Vec<&Change>, Vec<&Change>) =
        of(Kind::Testers).into_iter().partition(|c| c.have == OPEN);
    for (change, who) in open
        .into_iter()
        .map(|c| (c, "testers and anyone with its public link"))
        .chain(closed.into_iter().map(|c| (c, "testers")))
    {
        said.extend(quotes.named(group(change), "The group:", |name| {
            format!("Give build {build} to TestFlight group {name}: its {who} get it at once.")
        }));
    }

    for change in of(Kind::Encryption) {
        let uses = if change.want == Value::Bool(false) { "no encryption" } else { "encryption" };
        said.push(line(format!(
            "Tell Apple that build {build} uses {uses} that needs export papers: a legal statement, for good, and the \
             first about this build."
        )));
    }
    said.extend(demo(&of(Kind::Demo), new, brief));
    let answers = of(Kind::Age);
    if !answers.is_empty() {
        // An answer that says something, or changes one, isn't left among twenty that say no.
        let plain = |c: &&Change| !c.replaces() && (c.want == false || c.want == "NONE");
        let (no, first): (Vec<&Change>, Vec<&Change>) = answers.iter().copied().partition(plain);
        let lines = first.into_iter().chain(no).map(|c| age(c, quotes)).collect();
        said.push(Say::Many(ages(&answers, quotes), lines));
    }

    // "Another language" stands only for what fills an empty place in it. The app can have a language already that the
    // version doesn't have.
    let covered =
        |c: &Change| !c.replaces() && language(c, brief).is_some_and(|code| plan.languages.contains(code));
    let (replaced, empty): (Vec<&Change>, Vec<&Change>) =
        of(Kind::Text).into_iter().filter(|c| !covered(c)).partition(|c| c.replaces());
    let (put, put_instead): (Vec<&Change>, Vec<&Change>) =
        of(Kind::Build).into_iter().partition(|c| !c.replaces());
    for change in put_instead {
        said.push(line(format!("Put build {build} in place of build {}.", coded(&change.have, quotes))));
    }
    said.extend(texts("Replace", &replaced, brief, &quoted));
    let sum = |count: fn(&crate::place::Place) -> usize| plan.places.iter().map(count).sum::<usize>();
    let (gone, added, mixed) = (sum(|p| p.gone()), sum(|p| p.come()), sum(|p| usize::from(p.mixed())));
    let by_place = |does: &str, count: fn(&crate::place::Place) -> usize| {
        let each = plan.places.iter().filter_map(|p| {
            let (one, place) = phrase::place(&p.what);
            Some(format!("{does} {} for {place}.", self::count(count(p), one, &format!("{one}s"))?))
        });
        each.collect::<Vec<_>>()
    };
    said.extend(count(gone, "picture", "pictures").map(|n| {
        let lines = by_place("Replace", |p| p.gone());
        Say::Many(vec![line(format!("Replace {n}."))], lines)
    }));
    said.extend(count(mixed, "order of pictures", "orders of pictures").map(|n| {
        let mixed = plan.places.iter().filter(|p| p.mixed()).map(|p| phrase::place(&p.what));
        let lines =
            mixed.map(|(one, place)| format!("Change the order of the {one}s for {place}.")).collect();
        Say::Many(vec![line(format!("Replace {n}."))], lines)
    }));
    if !told::replaced(plan).is_empty() {
        said.push(line("A copy of what is replaced is saved on this computer first."));
        // Nothing gives a password back, and a secret isn't written down.
        if of(Kind::Demo).iter().any(|c| c.is_secret() && c.replaces()) {
            said.push(line("The old demo account can't be saved."));
        }
    }

    if new {
        said.push(line(format!(
            "Create version {} with the texts and pictures of the last one.",
            release.version
        )));
    }
    said.extend(put.iter().map(|_| line(format!("Put build {build} into the version."))));
    let another = "The store page gets another language:";
    said.extend(each(another, plan.languages.iter().cloned().collect()).map(|language| {
        let codes = plan.languages.iter().map(|code| format!("{another} {code}."));
        let theirs =
            of(Kind::Text).into_iter().filter(|c| covered(c)).map(|c| valued("Fill", c, brief, &quoted));
        Say::Valued(
            vec![language],
            codes.map(|c| (c.clone(), ENDS.map(|_| vec![line(&c)]), String::new())).chain(theirs).collect(),
            quoted.1.clone(),
        )
    }));
    said.extend(texts("Fill", &empty, brief, &quoted));
    said.extend(count(added, "picture", "pictures").map(|n| {
        let lines = by_place("Add", |p| p.come());
        Say::Many(vec![line(format!("Add {n}."))], lines)
    }));
    Asked::new(about, said)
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

/// How many, and which: each by its name if that isn't too much to read. Otherwise texts are told by their language,
/// and what belongs to no language still by its name.
fn texts(does: &str, all: &[&Change], brief: &Brief, quoted: &(&Quotes, String)) -> Option<Say> {
    let lines = all.iter().map(|c| valued(does, c, brief, quoted)).collect();
    (!all.is_empty()).then(|| Say::Valued(counted(does, all, brief), lines, quoted.1.clone()))
}

/// One of them, by itself.
fn alone(does: &str, change: &Change, brief: &Brief) -> String {
    let the = if does == "Fill" { "the empty" } else { "the" };
    match language(change, brief) {
        Some(code) => format!("{does} {the} {}, {code}.", words(change.what[code.len()..].trim())),
        None => format!("{does} {the} {}.", words(&change.what)),
    }
}

/// The same, and with what it will be. That is somebody's text, whoever wrote the brief, so it stands in quotes.
fn valued(does: &str, change: &Change, brief: &Brief, (quotes, file): &(&Quotes, String)) -> Text {
    let name = alone(does, change, brief);
    let comma = if language(change, brief).is_some() { "," } else { "" };
    let named = format!("{}{comma}", name.trim_end_matches('.'));
    match &change.want {
        Value::String(s) if !s.is_empty() => {
            (name, ENDS.map(|ends| quotes.text(&named, s, file, ends)), quotes.whole(s))
        }
        other => {
            (name, ENDS.map(|_| vec![line(format!("{named} with {}.", coded(other, quotes)))]), String::new())
        }
    }
}

fn counted(does: &str, all: &[&Change], brief: &Brief) -> Vec<Say> {
    let empty = if does == "Fill" { "empty " } else { "" };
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
    let how_many = |n, one: &str, more: &str| {
        count(n, &format!("{empty}{one}"), &format!("{empty}{more}")).map(|n| format!("{does} {n}"))
    };
    let named: Vec<String> = names.iter().map(name).collect();
    if named.join(", ").len() <= NAMES {
        let n = how_many(all.len(), "text or setting", "texts and settings");
        return n.and_then(|n| list(format!("{n}:"), named)).into_iter().collect();
    }
    let settings: Vec<String> =
        names.iter().filter(|(_, codes)| codes.is_empty()).map(|(n, _)| n.clone()).collect();
    let codes: BTreeSet<String> = all.iter().filter_map(|c| language(c, brief)).map(str::to_owned).collect();
    let n = how_many(settings.len(), "setting", "settings");
    let said = n.and_then(|n| list(format!("{n} of no language:"), settings.clone()));
    let n = how_many(all.len() - settings.len(), "text", "texts");
    said.into_iter().chain(n.and_then(|n| list(format!("{n}, in"), codes.into_iter().collect()))).collect()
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

/// One answer about age, by itself.
fn age(change: &Change, quotes: &Quotes) -> String {
    let name = change.what.strip_prefix(AGE).unwrap_or(&change.what);
    phrase::age(name, &change.want, change.replaces().then_some(&change.have), |v| coded(v, quotes))
}

/// The answers about age, together with those that change in the same way.
fn ages(changes: &[&Change], quotes: &Quotes) -> Vec<Say> {
    let mut ways: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for change in changes {
        let name = words(change.what.strip_prefix(AGE).unwrap_or(&change.what));
        ways.entry((coded(&change.want, quotes), until(change, quotes))).or_default().push(name);
    }
    let way = |((want, until), names): (&(String, String), &Vec<String>)| {
        let what = format!("You state about age {want}{until} for");
        if what.chars().count() <= 80 {
            return vec![Say::Each(what, names.clone())];
        }
        // Few answers are free text, and each of those is one of a kind.
        let mut said = vec![Say::List("You state another answer about age for".to_owned(), names.clone())];
        let texts = changes.iter().filter(|c| coded(&c.want, quotes) == *want);
        for change in texts {
            said.push(Say::List("It is".to_owned(), free(&change.want, quotes)));
            said.push(Say::List("Until now".to_owned(), free(&change.have, quotes)));
        }
        said
    };
    ways.iter().flat_map(way).collect()
}

/// What there was before, if there was something.
fn until(change: &Change, quotes: &Quotes) -> String {
    if change.replaces() { format!(", until now {},", coded(&change.have, quotes)) } else { String::new() }
}

/// When it goes out, and to whom. The way and the date are one sentence when both change.
fn goes_out(changes: &[&Change], quotes: &Quotes) -> Vec<Say> {
    let of = |name: &str| changes.iter().find(|c| c.what == name);
    let day = |v: &Value| v.as_str().and_then(phrase::date).unwrap_or_else(|| coded(v, quotes));
    let (way, date) = (of("release"), of("release date"));
    let known = |v: &Value| v.as_str().and_then(phrase::release);
    let mut said: Vec<String> = Vec::new();
    said.extend(way.map(|c| match known(&c.want) {
        Some((now, _)) => {
            format!("{}.", now.replace("its date", &date.map_or("its date".into(), |d| day(&d.want))))
        }
        None => format!("How it goes out: {}.", coded(&c.want, quotes)),
    }));
    if let Some(date) = date.filter(|_| way.is_none_or(|w| w.want != "SCHEDULED")) {
        let no = date.want.is_null();
        said.push(if no {
            "It has no date any more.".into()
        } else {
            format!("Not before {}.", day(&date.want))
        });
    }
    let way = way
        .filter(|c| c.replaces())
        .map(|c| known(&c.have).map_or_else(|| coded(&c.have, quotes), |k| k.1.into()));
    let was: Vec<String> =
        way.into_iter().chain(date.filter(|c| c.replaces()).map(|c| day(&c.have))).collect();
    if let (Some(last), false) = (said.last_mut(), was.is_empty()) {
        *last += &format!(" Until now: {}.", was.join(", "));
    }
    let steps = of("phased").map(|c| match c.want == Value::Bool(true) {
        true => Say::Many(vec![line(IN_STEPS)], vec![IN_STEPS.replacen("In", "Updates reach people in", 1)]),
        false => line("No longer in steps: the update goes to everyone at once."),
    });
    said.into_iter().map(line).chain(steps).collect()
}

/// An answer from one of Apple's lists, a number or a date. Anything else is somebody's text, and stands in quotes.
fn coded(value: &Value, quotes: &Quotes) -> String {
    let number = |s: &str| s.len() <= 18 && s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    let date =
        |s: &str| s.bytes().all(|b| b.is_ascii_digit() || b"TZ:.+-".contains(&b)) && moment(s).is_some();
    match value {
        Value::Null => "nothing".to_owned(),
        Value::Bool(true) => "yes".to_owned(),
        Value::Bool(false) => "no".to_owned(),
        Value::String(s) if s.is_empty() => "nothing".to_owned(),
        Value::String(s) if listed(s) || number(s) || date(s) => s.clone(),
        other => free(other, quotes).join(" "),
    }
}

fn free(value: &Value, quotes: &Quotes) -> Vec<String> {
    match value {
        Value::Null => vec!["nothing".to_owned()],
        Value::String(s) if s.is_empty() => vec!["nothing".to_owned()],
        Value::String(s) => quotes.pieces(s),
        other => quotes.pieces(&other.to_string()),
    }
}
