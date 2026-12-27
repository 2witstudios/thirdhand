//! What a rule is, and how rules arrive. `table` says how they combine.
//!
//! A rule that can't be read refuses the whole call: it could have been a "never".

use std::sync::LazyLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

use crate::place::Site;

/// What a rule answers, the stricter one greater.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Answer {
    /// It is done.
    Allow,
    /// The person is asked.
    Ask,
    /// It isn't done, whoever says yes.
    Never,
}

/// What a step does.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[allow(missing_docs)]
pub enum What {
    See,
    Change,
    Send,
    Delete,
    Pay,
    Publish,
    Install,
    Share,
    Upload,
    SignIn,
    Front,
    /// It can't be told.
    Unclear,
}

/// Every one, and its word.
pub const WHATS: [(What, &str); 12] = [
    (What::See, "see"),
    (What::Change, "change"),
    (What::Send, "send"),
    (What::Delete, "delete"),
    (What::Pay, "pay"),
    (What::Publish, "publish"),
    (What::Install, "install"),
    (What::Share, "share"),
    (What::Upload, "upload"),
    (What::SignIn, "sign_in"),
    (What::Front, "front"),
    (What::Unclear, "unclear"),
];

impl What {
    /// The word a rule has for it.
    pub fn word(self) -> &'static str {
        WHATS.iter().find(|(w, _)| *w == self).map_or("", |(_, word)| word)
    }
}

/// The longest name of a button in a rule, in characters. It is never cut: a part of it could be another's too.
pub(crate) const LONGEST: usize = 1000;

/// Where a rule holds.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Where {
    /// This app, by the system's name for it.
    App(String),
    /// Every app without a rule of its own.
    AnyApp,
    /// This website.
    Site(Site),
    /// Those under this host, on any port, and not the host itself.
    Under(String),
    /// Every website without a rule of its own, and one that can't be told.
    AnySite,
}

/// One line of the table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rule {
    /// Names it, for the log.
    pub id: String,
    /// What it says.
    pub answer: Answer,
    /// About what. Without it, about the place itself.
    pub what: Option<What>,
    /// Where. Without it, everywhere.
    pub place: Option<Where>,
    /// One button, by all that can be read of what it does.
    pub control: Option<String>,
    /// When it ends, in seconds since 1970.
    pub until: Option<u64>,
    /// How often it still counts.
    pub times: Option<u64>,
}

/// How much an agent may do where no rule says otherwise. Each is a table of its own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Level {
    /// Nothing.
    Off,
    /// What is known to be harmless, in apps and on websites that were allowed. The person is asked about the rest.
    #[default]
    Ask,
    /// Everything but signing in.
    Full,
}

static READY: LazyLock<[Vec<Rule>; 3]> = LazyLock::new(|| {
    use Answer::{Allow, Ask, Never};
    let rule = |level: &str, name: &str, answer, what, place| Rule {
        id: format!("{level}/{name}"),
        answer,
        what,
        place,
        control: None,
        until: None,
        times: None,
    };
    let table = |level: &str, apps, sites, other| {
        let mut rules = vec![
            rule(level, "apps", apps, None, Some(Where::AnyApp)),
            rule(level, "new_website", sites, None, Some(Where::AnySite)),
        ];
        rules.extend(WHATS.iter().map(|&(what, word)| {
            let answer = match what {
                What::See | What::Change | What::Front => Allow,
                What::SignIn => Ask,
                _ => other,
            };
            rule(level, word, answer, Some(what), None)
        }));
        rules
    };
    [table("off", Never, Never, Never), table("ask", Allow, Ask, Ask), table("full", Allow, Allow, Allow)]
});

impl Level {
    /// Its rules.
    pub fn rules(self) -> &'static [Rule] {
        &READY[self as usize]
    }
}

/// One of those who have a say: the computer, the agent's role, a role above it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layer {
    /// What it is called, for the log.
    pub name: String,
    /// What holds where its rules say nothing.
    pub level: Level,
    /// What it says otherwise.
    pub rules: Vec<Rule>,
}

/// Who is asking, and by which rules, as the server found out. Nothing an agent or a window says ends up here.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Caller {
    /// For the person to read. The agent chose it, so it proves nothing.
    pub name: String,
    /// What it is doing, if that can be told: "for this job" counts for as long as this is the same.
    pub job: Option<String>,
    /// All who have a say. The strictest counts.
    pub layers: Vec<Layer>,
    /// What the person said always to. Each turns an "ask" into an "allow".
    pub kept: Vec<Rule>,
}

impl Default for Caller {
    fn default() -> Caller {
        Caller::at(Level::Ask)
    }
}

impl Caller {
    /// Somebody of whom only this is known.
    pub fn at(level: Level) -> Caller {
        let layer = Layer { name: "this computer".into(), level, rules: Vec::new() };
        Caller { name: String::new(), job: None, layers: vec![layer], kept: Vec::new() }
    }

    /// What PurePoint says of an agent: the value of `dev.purepoint/caller`.
    pub fn read(said: &Value) -> Result<Caller, String> {
        let said = said.as_object().ok_or("The caller has to be an object.")?;
        let layers = list(said, "layers")?.iter().map(layer).collect::<Result<Vec<_>, _>>()?;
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
        let job = text(said, "job")?.map(|job| Ok::<_, String>([word("machine")?, word("agent")?, job]));
        let job = job.transpose()?.map(|parts| Value::from(parts.to_vec()).to_string());
        Ok(Caller { name: word("name")?, job, layers, kept })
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

fn layer(said: &Value) -> Result<Layer, String> {
    let said = said.as_object().ok_or("A layer has to be an object.")?;
    only(said, &["who", "name", "level", "rules"])?;
    if !matches!(text(said, "who")?.as_deref(), Some("machine" | "role")) {
        return Err("`who` has to be `machine` or `role`.".into());
    }
    let level = match text(said, "level")?.as_deref() {
        Some("ask") => Level::Ask,
        Some("full") => Level::Full,
        _ => return Err("`level` has to be `ask` or `full`.".into()),
    };
    let rules = list(said, "rules")?.iter().map(rule).collect::<Result<Vec<_>, _>>()?;
    if let Some(odd) = rules.iter().find(|r| r.times.is_some()) {
        return Err(format!("The rule {:?} counts, and isn't kept.", odd.id));
    }
    Ok(Layer { name: text(said, "name")?.unwrap_or_default(), level, rules })
}

fn rule(said: &Value) -> Result<Rule, String> {
    let read = || -> Result<Rule, String> {
        let of = said.as_object().ok_or("It has to be an object.")?;
        only(of, &["id", "answer", "what", "app", "site", "control", "until", "times"])?;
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
            (Some(app), None) => Some(if app == "*" { Where::AnyApp } else { Where::App(app) }),
            (None, Some(site)) => Some(website(&site)?),
            (None, None) => None,
        };
        let control = text(of, "control")?;
        if control.as_ref().is_some_and(|c| c.chars().count() > LONGEST) {
            return Err(format!("`control` has more than {LONGEST} characters."));
        }
        if what.is_none() && place.is_none() || control.is_some() && (what.is_none() || place.is_none()) {
            return Err("It doesn't say enough of what it is about.".into());
        }
        let until = text(of, "until")?;
        let until = until.map(|t| seconds(&t).ok_or_else(|| format!("`until` can't be {t:?}.")));
        let times = of.get("times").map(|n| n.as_u64().ok_or("`times` has to be a number."));
        let times = times.transpose()?;
        if times.is_some() && answer != Answer::Allow {
            return Err("Only an `allow` can count.".into());
        }
        Ok(Rule { id, answer, what, place, control, until: until.transpose()?, times })
    };
    read().map_err(|why| {
        let id = said.get("id").map_or_else(|| "without an id".to_owned(), Value::to_string);
        format!("The rule {id} can't be read: {why}")
    })
}

/// A website as a rule names it.
fn website(name: &str) -> Result<Where, String> {
    let host = |name: &str| Site::of(&format!("https://{name}/")) == Site::Host(name.to_owned());
    if name == "*" {
        return Ok(Where::AnySite);
    }
    if let Some(base) = name.strip_prefix("*.") {
        let number = base.rsplit('.').next().is_some_and(|end| end.bytes().all(|b| b.is_ascii_digit()));
        if !host(base) || base.contains(':') || number {
            return Err(format!("`site` can't be {name:?}."));
        }
        // Whoever wants one can have one there: "ana.github.io" is Ana's.
        if psl::suffix_str(base) == Some(base) {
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

/// The date by the computer's clock, in seconds since 1970. A clock that can't be right ends every rule.
pub fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(u64::MAX, |d: Duration| d.as_secs())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(rule: Value) -> Result<Rule, String> {
        super::rule(&rule)
    }

    #[test]
    fn what_a_call_says() {
        let caller = Caller::read(&json!({
            "agent": "ag-1a2b3c4d", "name": "Release notes", "machine": "studio", "job": "turn-1",
            "layers": [
                {"who": "machine", "name": "studio", "level": "ask", "rules": [
                    {"id": "cr-7k2m", "site": "bank.example", "answer": "never"}]},
                {"who": "role", "name": "release", "level": "full", "rules": [
                    {"id": "release/1", "site": "*", "answer": "never"},
                    {"id": "release/3", "what": "publish", "answer": "ask"}]}
            ],
            "kept": [{"id": "cr-9x4p", "what": "publish", "site": "github.com", "answer": "allow",
                "until": "2026-12-31T18:00:00Z", "times": 1}]
        }))
        .unwrap();
        assert_eq!((caller.name.as_str(), caller.layers.len()), ("Release notes", 2));
        assert_eq!(caller.layers[1].rules[0].place, Some(Where::AnySite));
        assert_eq!(caller.kept[0].until, Some(1_798_740_000));
        assert_eq!(caller.kept[0].place, Some(Where::Site(Site::Host("github.com".into()))));
        assert!(caller.job.unwrap().contains("ag-1a2b3c4d"));
    }

    #[test]
    fn what_cannot_be_read_refuses_the_call() {
        let layer = json!({"who": "machine", "name": "studio", "level": "ask", "rules": []});
        let with = |key: &str, value: Value| {
            let mut layer = layer.clone();
            layer[key] = value;
            json!({"layers": [layer]})
        };
        assert!(Caller::read(&json!({"layers": [layer]})).is_ok());
        for bad in [
            json!(null),
            json!({}),
            json!({"layers": []}),
            json!({"trust": "ask"}),
            with("level", json!("off")),
            with("level", json!("Full")),
            with("who", json!("child")),
            with("within", json!("full")),
            with("rules", json!({})),
            with("rules", json!([{"id": "a", "what": "send", "answer": "allow", "times": 1}])),
            with("rules", json!([{"id": "a", "answer": "never"}])),
            json!({"layers": [layer], "kept": [{"id": "a", "what": "send", "answer": "never"}]}),
            json!({"layers": [layer], "kept": "none"}),
            json!({"layers": [layer], "name": 7}),
        ] {
            assert!(Caller::read(&bad).is_err(), "{bad}");
        }
        let sound = json!({"id": "a", "answer": "allow", "what": "send", "site": "github.com"});
        assert!(read(sound.clone()).is_ok());
        let mut long = sound.clone();
        long["control"] = json!("é".repeat(1000));
        assert!(read(long).is_ok());
        for (key, value) in [
            ("id", json!("")),
            ("answer", json!("Allow")),
            ("what", json!("post")),
            ("app", json!("test.app")),
            ("site", json!("GitHub.com")),
            ("site", json!("https://github.com")),
            ("site", json!("github.com/")),
            ("site", json!("gіthub.com")),
            ("site", json!("*.com")),
            ("site", json!("*.co.uk")),
            ("site", json!("*.github.io")),
            ("site", json!("*.2.3.4")),
            ("site", json!("*example.com")),
            ("site", json!("a.*.example.com")),
            ("until", json!("2026-12-31")),
            ("until", json!("2026-02-30T00:00:00Z")),
            ("until", json!("2026-12-31T18:00:00+01:00")),
            ("until", json!(1_798_740_000)),
            ("times", json!(-1)),
            ("times", json!("1")),
            ("who", json!("release")),
            ("control", json!("é".repeat(1001))),
        ] {
            let mut bad = sound.clone();
            bad[key] = value;
            assert!(read(bad.clone()).is_err(), "{bad}");
        }
        assert!(read(json!({"id": "a", "answer": "allow", "what": "unclear", "control": "x"})).is_err());
        assert!(read(json!({"id": "a", "answer": "allow", "site": "a.example", "control": "x"})).is_err());
        assert!(read(json!({"id": "a", "answer": "never", "site": "*.example.com"})).is_ok());
    }

    #[test]
    fn dates() {
        for (date, seconds) in [
            ("1970-01-01T00:00:00Z", Some(0)),
            ("2000-02-29T00:00:01Z", Some(951_782_401)),
            ("2026-12-31T18:00:00.999Z", Some(1_798_740_000)),
            ("2100-02-29T00:00:00Z", None),
            ("2026-13-01T00:00:00Z", None),
            ("2026-00-01T00:00:00Z", None),
            ("2026-12-31T24:00:00Z", None),
            ("+026-12-31T18:00:00Z", None),
            ("2026-12-31T18:00:00.Z", None),
        ] {
            assert_eq!(super::seconds(date), seconds, "{date}");
        }
    }
}
