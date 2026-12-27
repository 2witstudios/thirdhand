//! What it comes to when a control is used, a command is chosen from one, or one among others is picked.

use crate::hands::{App, Kind};
use crate::known::{AT_ONCE, AT_ONCE_UNSPACED};
use crate::letters::{readable, spaced};
use crate::names::{self, Answers, amounts, answers};
use crate::risk::{Found, Risk, blank, opens, quoted, title, told};
use crate::says::{agreed, asked_of, refused, risks, said_around, scope, sentence};
use crate::view::{Control, Role, View};

/// How many controls a window has at most when it is about one thing.
const SMALL: usize = 40;

/// Whether using it only marks it.
pub(crate) fn chooses(c: &Control) -> bool {
    matches!(c.role, Role::Checkbox | Role::Radio)
}

/// A control that does something when it is used. It runs if its name is known.
pub(crate) fn used(app: &App, c: &Control, view: &View) -> Option<Found> {
    let around = scope(app, view, Some(c));
    let dialog = around.first().is_some_and(|w| w.role == Role::Dialog);
    // What a list holds is no warning: a price in a row is what is for sale.
    let texts = said_around(app, around, c, false);
    let sentences: Vec<&str> = texts.iter().copied().filter(|t| sentence(t)).collect();
    let warnings: Vec<&str> = texts.iter().copied().filter(|t| warns(t)).collect();
    let value = c.value.trim();
    let more = !value.is_empty() && value != c.label && c.tick.is_none();
    let mut found: Vec<Risk> = names::risks(&c.label);
    found.sort_unstable();
    if names::doubtful(&c.label) {
        found = vec![Risk::Unclear];
    }
    if more {
        found.extend(names::risks(value));
    }
    if names::file(&c.label) || app.kind == Kind::Files && opens(&c.label) {
        found.push(Risk::Open);
    }
    let mut says: Vec<&str> = Vec::new();
    // "Yes" says nothing by itself, and nobody knows of a window where it would do no harm.
    let (answer, agrees) = (answers(&c.label), names::agrees(&c.label));
    // A switch does something at once, whatever its name begins with: "Show my location".
    let known = if c.role == Role::Switch { names::known(&c.label) } else { names::harmless(&c.label) };
    let saves = names::saves(&c.label) && !c.page && app.kind != Kind::Browser;
    match answer {
        Some(Answers::Agrees) => {
            says = said_around(app, around, c, true);
            found.extend(agreed(&says));
            // It agrees to what is filled in and chosen as well.
            for set in around.iter().filter(|o| o.id != c.id && sets(o)) {
                found.extend(risks(&set.label).into_iter().chain(risks(&set.value)));
                found.push(Risk::Unclear);
            }
        }
        Some(Answers::Refuses) => {
            let all = said_around(app, around, c, true);
            found.extend(refused(&all, &c.label, dialog));
            says.clone_from(&sentences);
        }
        // "Replace the old one?" In a large window that is about something else.
        None if saves && dialog => {
            found.extend(asked_of(&sentences));
            says.clone_from(&sentences);
        }
        None if saves && !more => {}
        None if found.is_empty() && !more && known => {}
        None => {
            if found.is_empty() {
                found.push(Risk::Unclear);
            }
            found.extend(warnings.iter().flat_map(|t| risks(t)));
            says = if agrees {
                texts.clone()
            } else if around.len() <= SMALL {
                texts.iter().copied().filter(|t| sentence(t) || warns(t)).collect()
            } else {
                warnings
            };
        }
    }
    if view.cut && (answer.is_some() || saves && dialog) || more && saves {
        found.push(Risk::Unclear);
    }
    let mut found = Found::all(found, title(c))?;
    let written = around.iter().any(|a| a.role == Role::Area && !a.value.trim().is_empty());
    // Every site's buttons come from the same browser, so there a habit would be for all of them.
    let site = app.kind == Kind::Browser && c.page;
    let shown = !(view.cut || site || written || more || agrees && says.is_empty());
    if found.risks == [Risk::Unclear] && shown && !at_once(&texts) && told(&c.label) {
        // What it says is part of what it is, where it only answers or stands in a window that asks.
        let mut habit = vec![app.key.clone(), c.role.word().to_owned(), c.label.clone()];
        if agrees || answer.is_some() {
            habit.extend(says.iter().map(|&t| t.to_owned()));
            habit.extend(around.iter().filter(|o| o.id != c.id && sets(o)).map(|o| o.label.clone()));
        } else if dialog {
            habit.extend(texts.iter().map(|&t| t.to_owned()));
        }
        found.habit = Some(habit);
    }
    found.says = says.into_iter().map(str::to_owned).collect();
    Some(found)
}

/// Whether a text beside a button speaks of a risk: a sentence that does, or "Total: $49".
fn warns(text: &str) -> bool {
    !amounts(text).is_empty() || sentence(text) && !risks(text).is_empty()
}

/// Whether something is filled in or chosen in it, or could have been.
fn sets(c: &Control) -> bool {
    let holds = c.role.writes() || c.role.counts() || c.role == Role::Popup;
    c.of.is_none() && (c.tick.is_some() || c.secure || holds && !c.value.trim().is_empty())
}

/// A command from a button that opens a list of them: Share, then Mail. It is a button like any other, with
/// a name in two parts.
pub(crate) fn command(app: &App, of: &Control, option: &Control, view: &View) -> Option<Found> {
    let c = Control { page: of.page || option.page, ..option.clone() };
    let mut found = names::risks(&of.label);
    if found.is_empty() && names::sorts(&of.label) && names::risks(&option.label).is_empty() && told(&c.label)
    {
        return None;
    }
    let one = used(app, &c, view);
    let (says, habit) = one.as_ref().map_or((Vec::new(), None), |f| (f.says.clone(), f.habit.clone()));
    let only_unknown = found.is_empty();
    found.extend(one.into_iter().flat_map(|f| f.risks));
    let name = [&of.label, &option.label].map(|l| if blank(l) { "no name" } else { l });
    let mut found = Found::all(found, quoted(&name.join(" > ")))?;
    found.says = says;
    found.habit = habit.filter(|_| only_unknown && told(&of.label)).map(|mut h| {
        h.insert(2, of.label.clone());
        h
    });
    Some(found)
}

/// One among others. It runs unless its name says that it does more than choose.
pub(crate) fn choice(app: &App, c: &Control, view: &View) -> Option<Found> {
    if blank(&c.label) {
        return Some(Found::new(Risk::Unclear, title(c)));
    }
    if c.role == Role::Row {
        // What is in a row was written by anyone. Only a short one can be the name of something to do, and
        // a price in it is no more than a price.
        let short = spaced(&readable(&c.label)).split_whitespace().count() <= 4;
        return Found::all(if short { names::worded(&c.label) } else { Vec::new() }, title(c));
    }
    let texts = said_around(app, scope(app, view, Some(c)), c, true);
    let shows = matches!(c.role, Role::Tab | Role::Disclosure) || c.role.unfolds();
    let mut found = names::risks(&c.label);
    if found.is_empty() && !shows && (view.cut || at_once(&texts)) {
        found.push(Risk::Unclear);
    }
    with(texts, Found::all(found, title(c)))
}

pub(crate) fn pick(app: &App, of: &Control, option: &Control, view: &View) -> Option<Found> {
    if blank(&option.label) {
        return Some(Found::new(Risk::Unclear, "an option with no name"));
    }
    let texts = said_around(app, scope(app, view, Some(of)), of, true);
    let mut found = names::risks(&option.label);
    found.extend(names::risks(&of.label));
    if found.is_empty() && (view.cut || at_once(&texts)) {
        found.push(Risk::Unclear);
    }
    let name = if blank(&of.label) { String::new() } else { format!(" for {}", quoted(&of.label)) };
    with(texts, Found::all(found, format!("{}{name}", quoted(&option.label))))
}

fn with(texts: Vec<&str>, found: Option<Found>) -> Option<Found> {
    let mut found = found?;
    found.says = texts.into_iter().filter(|t| sentence(t)).map(str::to_owned).collect();
    Some(found)
}

fn at_once(texts: &[&str]) -> bool {
    texts
        .iter()
        .map(|t| spaced(&readable(t)))
        .any(|w| names::has(&w, AT_ONCE) || names::holds(&w, AT_ONCE_UNSPACED))
}
