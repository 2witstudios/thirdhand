//! How rules arrive, as JSON. The page of permissions says what each word means.
//!
//! A rule that can't be read refuses the whole call: it could have been a "never".

use serde_json::{Map, Value};

use crate::place::Site;
use crate::rules::{Answer, Caller, LONGEST, Layer, Level, Rule, WHATS, What, Where, Whose};
use crate::table::named;
use crate::text::plainly;

impl Caller {
    /// What whoever starts agents says of one, with every call.
    pub fn read(said: &Value) -> Result<Caller, String> {
        let said = said.as_object().ok_or("The caller has to be an object.")?;
        only(said, &["agent", "name", "machine", "job", "layers", "kept"])?;
        let layers = list(said, "layers")?.iter().enumerate().map(layer).collect::<Result<Vec<_>, _>>()?;
        if layers.is_empty() {
            return Err("The caller has no layers.".into());
        }
        let kept = match said.get("kept") {
            None => Vec::new(),
            Some(_) => list(said, "kept")?.iter().map(rule).collect::<Result<Vec<_>, _>>()?,
        };
        if let Some(odd) = kept.iter().find(|r| r.answer != Answer::Allow) {
            return Err(format!("The rule {:?} is kept and allows nothing.", odd.id));
        }
        let word = |key| text(said, key).map(Option::unwrap_or_default);
        // Without a name of its own another agent's job could pass for it.
        let of = |key| text(said, key)?.ok_or_else(|| format!("A `job` needs its `{key}`."));
        let job = text(said, "job")?.map(|job| Ok::<_, String>([of("machine")?, of("agent")?, job]));
        let job = job.transpose()?.map(|parts| Value::from(parts.to_vec()).to_string());
        let agent = text(said, "machine")?.zip(text(said, "agent")?).map(|(on, id)| Whose::Agent(on, id));
        Ok(Caller { name: word("name")?, agent, job, until_closed: false, layers, own: Vec::new(), kept })
    }
}

fn list<'v>(of: &'v Map<String, Value>, key: &str) -> Result<&'v Vec<Value>, String> {
    of.get(key).and_then(Value::as_array).ok_or_else(|| format!("`{key}` has to be a list."))
}

fn text(of: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    match of.get(key) {
        None => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(s.clone())),
        Some(_) => Err(format!("`{key}` has to be text.")),
    }
}

fn only(of: &Map<String, Value>, keys: &[&str]) -> Result<(), String> {
    let odd = of.keys().find(|k| !keys.contains(&k.as_str()));
    odd.map_or(Ok(()), |k| Err(format!("`{k}` isn't known.")))
}

fn layer((at, said): (usize, &Value)) -> Result<Layer, String> {
    let said = said.as_object().ok_or("A layer has to be an object.")?;
    only(said, &["who", "name", "level", "rules"])?;
    let who = if at == 0 { "machine" } else { "role" };
    if text(said, "who")?.as_deref() != Some(who) {
        return Err(format!("`who` of layer {} has to be `{who}`.", at + 1));
    }
    let level = match text(said, "level")?.as_deref() {
        Some("ask") => Level::Ask,
        Some("full") => Level::Full,
        _ => return Err("`level` has to be `ask` or `full`.".into()),
    };
    let rules = list(said, "rules")?.iter().map(rule).collect::<Result<Vec<_>, _>>()?;
    // The person's own rules for this computer can count a number of times. A role is a file, and nothing in it runs out.
    if let Some(odd) = rules.iter().find(|r| r.exactly.is_some() || at > 0 && r.times.is_some()) {
        return Err(format!("The rule {:?} has `times` or `exactly`, which can't be there.", odd.id));
    }
    Ok(Layer { name: text(said, "name")?.unwrap_or_default(), level, rules })
}

fn rule(said: &Value) -> Result<Rule, String> {
    let read = || -> Result<Rule, String> {
        let of = said.as_object().ok_or("It has to be an object.")?;
        only(of, &["id", "answer", "what", "app", "site", "control", "exactly", "until", "times"])?;
        let id = text(of, "id")?.ok_or("It has no `id`.")?;
        let answer = match text(of, "answer")?.as_deref() {
            Some("allow") => Answer::Allow,
            Some("ask") => Answer::Ask,
            Some("never") => Answer::Never,
            _ => return Err("`answer` has to be `allow`, `ask` or `never`.".into()),
        };
        let what = text(of, "what")?.map(|word| {
            let known = WHATS.iter().find(|(_, w)| *w == word).map(|(what, _)| *what);
            known.ok_or_else(|| format!("`what` can't be {word:?}."))
        });
        let what = what.transpose()?;
        let place = match (text(of, "app")?, text(of, "site")?) {
            (Some(_), Some(_)) => return Err("It has an `app` and a `site`.".into()),
            (Some(app), None) if app != plainly(&app).trim() => {
                return Err("`app` has odd characters.".into());
            }
            (Some(app), None) => Some(if app == "*" { Where::AnyApp } else { Where::App(app) }),
            (None, Some(site)) => Some(website(&site)?),
            (None, None) => None,
        };
        let control = text(of, "control")?;
        let exactly = text(of, "exactly")?;
        if [&control, &exactly].into_iter().flatten().any(|t| t.chars().count() > LONGEST) {
            return Err(format!("`control` or `exactly` has more than {LONGEST} characters."));
        }
        if control.as_ref().is_some_and(|c| named(c).is_empty()) {
            return Err("`control` is no name of a button.".into());
        }
        // A button is allowed for one thing and with all that is around it. A "never" or "ask" needs only its name.
        let allows = answer == Answer::Allow;
        let sound = match (&control, &exactly) {
            (None, None) => what.is_some() || place.is_some(),
            (Some(_), Some(_)) => allows && what.is_some() && place.is_some(),
            (Some(_), None) => !allows && place.is_some(),
            (None, Some(_)) => false,
        };
        if !sound {
            return Err("It says too little or too much of what it is about.".into());
        }
        if allows && what == Some(What::Upload) && !for_files(&place, exactly.as_deref()) {
            return Err(FILES.into());
        }
        let until = text(of, "until")?;
        let until = until.map(|t| seconds(&t).ok_or_else(|| format!("`until` can't be {t:?}.")));
        let times = of.get("times").map(|n| n.as_u64().ok_or("`times` has to be a number."));
        let times = times.transpose()?;
        if times.is_some() && answer != Answer::Allow {
            return Err("Only an `allow` can count.".into());
        }
        Ok(Rule { id, answer, what, place, control, exactly, until: until.transpose()?, times })
    };
    read().map_err(|why| {
        let id = said.get("id").map_or_else(|| "without an id".to_owned(), Value::to_string);
        format!("The rule {id} can't be read: {why}")
    })
}

/// Whether what allows files for websites is for one button by all that is around it, or for one folder and one website.
fn for_files(place: &Option<Where>, exactly: Option<&str>) -> bool {
    match exactly.map(serde_json::from_str::<Value>) {
        Some(Ok(Value::Object(of))) => {
            let folder = of.get("folder").and_then(Value::as_str).filter(|_| of.len() == 1);
            matches!(place, Some(Where::Site(_))) && folder.is_some_and(|f| f.ends_with(['/', '\\']))
        }
        Some(Ok(all)) => all.is_array(),
        _ => false,
    }
}

const FILES: &str = "`upload` can't be allowed for every file. For one folder and one website, put a rule in `kept`: its \
`site`, such as `shop.example.org`, as `control` the name of the button in the window for files, such as `Open`, and as \
`exactly` the text `{\"folder\":\"C:\\\\Photos\\\\\"}`. “Always” in the question for a file makes such a rule";

/// A website as a rule names it.
fn website(name: &str) -> Result<Where, String> {
    let host = |name: &str| Site::of(&format!("https://{name}/")) == Site::Host(name.to_owned());
    // There is nothing under an address of numbers.
    let last = |name: &str| name.split(':').next().and_then(|n| n.rsplit('.').next()).map(str::to_owned);
    let number = |name: &str| {
        last(name)
            .is_some_and(|l| l.starts_with("0x") || !l.is_empty() && l.bytes().all(|b| b.is_ascii_digit()))
    };
    if name == "*" {
        return Ok(Where::AnySite);
    }
    if let Some(base) = name.strip_prefix("*.") {
        if !host(base) || number(base) {
            return Err(format!("`site` can't be {name:?}."));
        }
        // Whoever wants one can have one there: "ana.github.io" is Ana's.
        let name = base.split(':').next().unwrap_or(base);
        if psl::suffix_str(name) == Some(name) {
            return Err(format!("{base:?} is shared by strangers, so each has to be named."));
        }
        return Ok(Where::Under(base.to_owned()));
    }
    if host(name) {
        Ok(Where::Site(Site::Host(name.to_owned())))
    } else {
        Err(format!("`site` can't be {name:?}."))
    }
}

/// "2026-12-31T18:00:00Z" in seconds since 1970. A part of a second is left out, so it ends no later.
fn seconds(date: &str) -> Option<u64> {
    let date = date.strip_suffix('Z')?;
    let (date, part) = date.split_once('.').unwrap_or((date, "0"));
    let form = |b: (usize, u8)| match b.0 {
        4 | 7 => b.1 == b'-',
        10 => b.1 == b'T',
        13 | 16 => b.1 == b':',
        _ => b.1.is_ascii_digit(),
    };
    let sound = date.len() == 19 && date.bytes().enumerate().all(form);
    if !sound || part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = |from: usize, to: usize| date.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (hour, minute, second) = (n(11, 13)?, n(14, 16)?, n(17, 19)?);
    let leap = |y: u64| y.is_multiple_of(4) && !y.is_multiple_of(100) || y.is_multiple_of(400);
    let days = [31, if leap(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let in_month = *days.get(usize::try_from(month.checked_sub(1)?).ok()?)?;
    if year < 1970 || !(1..=in_month).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let years: u64 = (1970..year).map(|y| if leap(y) { 366 } else { 365 }).sum();
    let months: u64 = days.iter().take(usize::try_from(month - 1).ok()?).sum();
    Some((((years + months + day - 1) * 24 + hour) * 60 + minute) * 60 + second)
}
