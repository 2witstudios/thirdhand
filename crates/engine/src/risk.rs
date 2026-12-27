//! Whether a step is one for the person to decide. It is, unless all it reaches is known to do no harm;
//! the risk only says what the question is called, and what no job and no habit may cover.

use std::fmt;

use crate::hands::{Action, App, Kind};
use crate::known::{AT_ONCE, AT_ONCE_UNSPACED, OPENS};
use crate::letters::{disguised, readable, spaced};
use crate::names::{self, Answers, answers};
use crate::reach::{Cursor, Thing, reach};
use crate::says::{agreed, refused, said_around, scope, sentence};
use crate::text::plainly;
use crate::view::{Control, Role, View};

/// Why a person should decide.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Risk {
    /// It costs money.
    Pay,
    /// Something is lost.
    Delete,
    /// Others can see it or get it.
    Publish,
    /// It goes to other people.
    Send,
    /// It puts a program on the computer, or lets one run.
    Install,
    /// It opens a file, which can run it.
    Open,
    /// It goes to an address, which can carry data out.
    Go,
    /// The agent says so.
    Marked,
    /// It isn't known to do no harm.
    Unclear,
}

impl fmt::Display for Risk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Risk::Send => "sends something",
            Risk::Delete => "deletes something",
            Risk::Pay => "costs money",
            Risk::Publish => "makes something public",
            Risk::Install => "installs or runs something",
            Risk::Open => "opens a file",
            Risk::Go => "goes to an address",
            Risk::Unclear => "isn't known to be harmless",
            Risk::Marked => "is risky, the agent says",
        })
    }
}

/// How many controls a window has at most when it only asks something.
const SMALL: usize = 40;

/// Why a person should decide on something.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Found {
    /// Every risk in it, the gravest first. A job has to cover them all.
    pub(crate) risks: Vec<Risk>,
    /// What it is called.
    pub(crate) title: String,
    /// What the window says that this agrees to, refuses or is about.
    pub(crate) says: Vec<String>,
    /// What a "don't ask again" would be for, from the app inwards. Nothing if there can't be one.
    pub(crate) habit: Option<Vec<String>>,
}

impl Found {
    fn new(risk: Risk, title: impl Into<String>) -> Found {
        Found { risks: vec![risk], title: title.into(), says: Vec::new(), habit: None }
    }

    fn all(risks: Vec<Risk>, title: String) -> Option<Found> {
        (!risks.is_empty()).then_some(Found { risks, title, says: Vec::new(), habit: None })
    }
}

/// Why a person should decide on this. Nothing if all of it is known to do no harm.
pub(crate) fn of(app: &App, action: &Action, view: &View, marked: bool) -> Option<Found> {
    let mut found: Vec<Found> = Vec::new();
    for one in reach(app, action, view).iter().filter_map(|t| judged(app, t, view)) {
        if !found.contains(&one) {
            found.push(one);
        }
    }
    if marked {
        let title = if found.is_empty() { called(action) } else { String::new() };
        found.push(Found::new(Risk::Marked, title));
    }
    let habit = if let [one] = &found[..] { one.habit.clone() } else { None };
    let mut risks: Vec<Risk> = found.iter().flat_map(|f| f.risks.iter().copied()).collect();
    risks.sort_unstable();
    risks.dedup();
    let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).filter(|t| !t.is_empty()).collect();
    let mut all = Found::all(risks, titles.join(" and "))?;
    all.habit = habit;
    for text in found.into_iter().flat_map(|f| f.says) {
        if !all.says.contains(&text) {
            all.says.push(text);
        }
    }
    Some(all)
}

fn judged(app: &App, thing: &Thing, view: &View) -> Option<Found> {
    match thing {
        Thing::Used(c) if chooses(c) => choice(app, c, view),
        Thing::Used(c) => used(app, c, view),
        Thing::Chosen(c) if names::agrees(&c.label) || answers(&c.label).is_some() => used(app, c, view),
        Thing::Chosen(c) | Thing::Set(c) => choice(app, c, view),
        Thing::Opened(c) if app.kind == Kind::Files || names::file(&c.label) => {
            Some(Found::new(Risk::Open, format!("open {}", title(c))))
        }
        Thing::Opened(c) if c.role == Role::Row => choice(app, c, view),
        Thing::Opened(c) => used(app, c, view),
        Thing::Picked { of, option } => pick(app, of, option, view),
        Thing::Item(path) => item(app, path),
        Thing::Written(Cursor::In(c)) if c.role.writes() => None,
        Thing::Written(_) => Some(Found::new(Risk::Unclear, "type where no text field is known to be")),
        Thing::Sent(field) => Some(sent(app, field.as_ref())),
        Thing::Address(c) => {
            let title = format!("go to {}, by {}", host(&c.value), quoted(&c.value));
            Some(Found::new(Risk::Go, title))
        }
        Thing::Removed(all) => {
            let names: Vec<String> = all.iter().map(title).collect();
            let what = if names.is_empty() { "whatever is selected".to_owned() } else { names.join(", ") };
            Some(Found::new(Risk::Delete, format!("delete {what}")))
        }
        Thing::File(path) => Some(Found::new(Risk::Open, format!("open {}", quoted(path)))),
        Thing::Dark(why) => Some(Found::new(Risk::Unclear, *why)),
    }
}

/// Whether using it only marks it.
fn chooses(c: &Control) -> bool {
    matches!(c.role, Role::Checkbox | Role::Radio)
}

/// A control that does something when it is used. It runs if its name is known.
fn used(app: &App, c: &Control, view: &View) -> Option<Found> {
    let around = scope(app, view, Some(c));
    let texts = said_around(app, around, c);
    let value = c.value.trim();
    let more = !value.is_empty() && value != c.label && c.tick.is_none();
    let mut risks = names::risks(&c.label);
    if more {
        risks.extend(names::risks(value));
    }
    if names::file(&c.label) || app.kind == Kind::Files && opens(&c.label) {
        risks.push(Risk::Open);
    }
    let sentences: Vec<&str> = texts.iter().copied().filter(|t| sentence(t)).collect();
    let mut says = Vec::new();
    // "Yes" says nothing by itself, and nobody knows of a window where it would do no harm.
    let (answer, agrees) = (answers(&c.label), names::agrees(&c.label));
    match answer {
        Some(_) if view.cut => risks.push(Risk::Unclear),
        Some(Answers::Agrees) => {
            risks.extend(agreed(&texts));
            says = texts.clone();
        }
        Some(Answers::Refuses) => {
            risks.extend(refused(&texts, &c.label));
            says.clone_from(&sentences);
        }
        None if names::saves(&c.label) && !c.page && app.kind != Kind::Browser => {
            // "Replace the old one?" In a large window that is about something else.
            if around.first().is_some_and(|w| w.role == Role::Dialog) {
                risks.extend(sentences.iter().flat_map(|t| crate::says::risks(t)));
                says.clone_from(&sentences);
            }
        }
        None if risks.is_empty() && !more && names::harmless(&c.label) => {}
        None => {
            if risks.is_empty() {
                risks.push(Risk::Unclear);
            }
            // A small window is about one thing. In a large one, a warning is about something else.
            if agrees {
                risks.extend(texts.iter().flat_map(|t| crate::says::risks(t)));
                says.clone_from(&texts);
            } else if around.len() <= SMALL {
                risks.extend(sentences.iter().flat_map(|t| crate::says::risks(t)));
                says.clone_from(&sentences);
            }
        }
    }
    risks.sort_unstable();
    risks.dedup();
    let mut found = Found::all(risks, title(c))?;
    // What it says is part of what it is, where it only answers or stands in a window that asks.
    let asks = agrees || answer.is_some() || around.first().is_some_and(|w| w.role == Role::Dialog);
    let written = around.iter().any(|a| a.role == Role::Area && !a.value.trim().is_empty());
    // Every site's buttons come from the same browser, so there a habit would be for all of them.
    let site = app.kind == Kind::Browser && c.page;
    let shown = !(view.cut || site || written || more || warns(around, c));
    let mild =
        found.risks == [Risk::Unclear] || found.risks == names::risks(&c.label) && names::doubtful(&c.label);
    if mild && shown && !at_once(&texts) && told(&c.label) && !(agrees && says.is_empty()) {
        let mut habit = vec![app.key.clone(), c.role.word().to_owned(), c.label.clone()];
        habit.extend(says.iter().filter(|_| asks).map(|&t| t.to_owned()));
        found.habit = Some(habit);
    }
    found.says = says.into_iter().map(str::to_owned).collect();
    Some(found)
}

/// Whether the window warns of something, though in a large one it may be about something else. What a list
/// holds is no warning: a price in a row is what is for sale.
fn warns(around: &[Control], c: &Control) -> bool {
    let others = around.iter().filter(|o| o.id != c.id && o.role != Role::Row && !o.role.writes());
    others.flat_map(|o| [&o.label, &o.value]).any(|t| sentence(t) && !crate::says::risks(t).is_empty())
}

/// Whether a person who reads the name knows what it says.
fn told(label: &str) -> bool {
    !blank(label) && !disguised(&spaced(&readable(label)))
}

/// The names of keys, menus and buttons with which an app that keeps files opens them.
fn opens(label: &str) -> bool {
    names::has(&spaced(&readable(label)), &OPENS)
}

fn blank(label: &str) -> bool {
    readable(label).trim().is_empty()
}

/// One among others. It runs unless its name says that it does more than choose.
fn choice(app: &App, c: &Control, view: &View) -> Option<Found> {
    if blank(&c.label) {
        return Some(Found::new(Risk::Unclear, title(c)));
    }
    let texts = said_around(app, scope(app, view, Some(c)), c);
    if c.role == Role::Row {
        // What is in a row was written by anyone. Only a short one can be the name of something to do.
        let short = spaced(&readable(&c.label)).split_whitespace().count() <= 4;
        let mut risks = if short { names::risks(&c.label) } else { Vec::new() };
        risks.retain(|r| *r != Risk::Unclear && (*r != Risk::Pay || names::amounts(&c.label).is_empty()));
        return Found::all(risks, title(c));
    }
    let mut risks = names::risks(&c.label);
    let shows = matches!(c.role, Role::Tab | Role::Disclosure) || c.role.unfolds();
    if risks.is_empty() && !shows && at_once(&texts) {
        risks.push(Risk::Unclear);
    }
    let mut found = Found::all(risks, title(c))?;
    found.says = texts.into_iter().filter(|t| sentence(t)).map(str::to_owned).collect();
    Some(found)
}

fn pick(app: &App, of: &Control, option: &Control, view: &View) -> Option<Found> {
    if blank(&option.label) {
        return Some(Found::new(Risk::Unclear, "an option with no name"));
    }
    let mut risks = names::risks(&option.label);
    risks.extend(names::risks(&of.label));
    let texts = said_around(app, scope(app, view, Some(of)), of);
    if risks.is_empty() && at_once(&texts) {
        risks.push(Risk::Unclear);
    }
    let name = if blank(&of.label) { String::new() } else { format!(" for {}", quoted(&of.label)) };
    let mut found = Found::all(risks, format!("{}{name}", quoted(&option.label)))?;
    found.says = texts.into_iter().filter(|t| sentence(t)).map(str::to_owned).collect();
    Some(found)
}

fn at_once(texts: &[&str]) -> bool {
    texts
        .iter()
        .map(|t| spaced(&readable(t)))
        .any(|w| names::has(&w, &AT_ONCE) || names::holds(&w, &AT_ONCE_UNSPACED))
}

fn item(app: &App, path: &[String]) -> Option<Found> {
    let last = path.last().map_or("", String::as_str);
    let mut risks: Vec<Risk> = path.iter().flat_map(|p| names::risks(p)).collect();
    if names::file(last) || app.kind == Kind::Files && path.iter().any(|p| opens(p)) {
        risks.push(Risk::Open);
    }
    let inner = &path[..path.len().saturating_sub(1)];
    // A menu that shows things can have another in it that doesn't: View > Developer.
    let shows = |p: &String| names::looking(p) || names::harmless(p);
    let looks = inner.first().is_some_and(|p| names::looking(p)) && inner.iter().all(shows)
        || inner.iter().any(|p| names::sorts(p));
    let known = !blank(last) && (looks || names::harmless(last) || names::saves(last));
    if risks.is_empty() && !known {
        risks.push(Risk::Unclear);
    }
    let mut found = Found::all(risks, quoted(&path.join(" > ")))?;
    if found.risks == [Risk::Unclear] && path.iter().all(|p| told(p)) {
        let mut habit = vec![app.key.clone(), "menu".to_owned()];
        habit.extend(path.iter().cloned());
        found.habit = Some(habit);
    }
    Some(found)
}

fn sent(app: &App, field: Option<&Control>) -> Found {
    match field {
        Some(c) => {
            let sends = app.kind == Kind::Messenger || c.page || c.role == Role::Area;
            let risk = if sends { Risk::Send } else { Risk::Unclear };
            Found::new(risk, format!("Return in {}, which has {}", title(c), quoted(&c.value)))
        }
        None if app.kind == Kind::Messenger => {
            Found::new(Risk::Send, "Return, which may send what is written")
        }
        None => Found::new(Risk::Unclear, "Return, with nothing that shows what it does"),
    }
}

/// The app's words, which can't end their own quotes.
pub(crate) fn quoted(s: &str) -> String {
    format!("“{}”", plainly(s))
}

/// What to call a control when asking about it.
fn title(c: &Control) -> String {
    let value = c.value.trim();
    match (blank(&c.label), value.is_empty() || value == c.label || c.role.writes()) {
        (true, true) => format!("a {} with no name", c.role.word()),
        (true, false) => format!("a {} that says {}", c.role.word(), quoted(value)),
        (false, true) => quoted(&c.label),
        (false, false) => format!("{}, {}", quoted(&c.label), quoted(value)),
    }
}

fn called(action: &Action) -> String {
    match action {
        Action::Menu(item) => quoted(&item.path.join(" > ")),
        Action::Keys(chord, _) => chord.to_string(),
        Action::Pick { option, .. } => quoted(&option.label),
        a => a.control().map_or(String::new(), title),
    }
}

/// Where an address leads, whatever else it says: `https://bank.example.com:x@evil.example.com/` leads to
/// evil.example.com, and so does `evil.example.com/?https://bank.example.com`.
fn host(address: &str) -> String {
    let clear = readable(address);
    let clear = clear.trim();
    let scheme = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    let rest = match clear.split_once(':') {
        // Browsers don't care how many slashes there are, or which.
        Some((s, rest)) if ["http", "https"].iter().any(|web| s.eq_ignore_ascii_case(web)) => {
            rest.trim_start_matches(['/', '\\'])
        }
        Some((s, rest)) if scheme(s) => rest.strip_prefix("//").unwrap_or(clear),
        _ => clear,
    };
    let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest);
    plainly(host.rsplit('@').next().unwrap_or(host).trim())
}
