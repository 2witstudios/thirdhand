//! What it comes to when a button is used, or a command is chosen from one.

use crate::asking::along;
use crate::choosing::{at_once, commits};
use crate::hands::{App, Kind};
use crate::names::{self, Answers, amounts, answers};
use crate::risk::{Found, Risk, blank, opens, quoted, title, told};
use crate::says::{agreed, asked_of, refused, risks, said_around, scope, sentence};
use crate::view::{Control, Role, View};

/// How many controls a window has at most when it is about one thing.
const SMALL: usize = 40;

/// Whether using it chooses it, or turns it on or off.
pub(crate) fn chooses(c: &Control) -> bool {
    matches!(c.role, Role::Checkbox | Role::Radio | Role::Switch)
}

/// Whether anything about it can be remembered. A page is written by somebody else each time.
pub(crate) fn kept(c: &Control) -> bool {
    !c.page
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
    let mut found: Vec<Risk> =
        if c.role == Role::Link && names::place(&c.label) { Vec::new() } else { names::risks(&c.label) };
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
    // A known name counts in a window that says nothing against it. In a large one only a sentence does: what
    // costs something there is for sale.
    let small = around.len() <= SMALL;
    let against = |t: &&str| if small { warns(t) } else { sentence(t) && warns(t) };
    let place = c.role == Role::Link && names::place(&c.label);
    let known = (place || names::harmless(&c.label)) && !texts.iter().any(against) && !at_once(&sentences);
    let saves = names::saves(&c.label) && !c.page && app.kind != Kind::Browser;
    // What was chosen there ran because this would be judged.
    let chosen = around.iter().any(|o| o.id != c.id && o.of.is_none() && chosen(o));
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
            // In a dialog with something to fill in or to commit it only drops that.
            let form = dialog
                && around.iter().any(|o| {
                    o.id != c.id && (o.role.writes() || o.role == Role::Button && commits(&o.label))
                });
            found.extend(refused(&all, &c.label, form));
            says.clone_from(&sentences);
        }
        // "Replace the old one?" In a large window that is about something else.
        None if saves && dialog && !chosen => {
            found.extend(asked_of(&sentences));
            says.clone_from(&sentences);
        }
        None if saves && !more && !chosen => {}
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
    if !found.is_only_unknown() && names::binds(&c.label) {
        found.risks.push(Risk::Unclear);
    }
    let shown = !(view.cut || more || agrees && says.is_empty());
    if found.risks == [Risk::Unclear] && kept(c) && shown && !at_once(&texts) && told(&c.label) {
        let mut habit = vec![app.key.clone(), c.role.word().to_owned(), c.label.clone()];
        if agrees || answer.is_some() {
            habit.extend(says.iter().map(|&t| t.to_owned()));
        } else if dialog {
            habit.extend(texts.iter().map(|&t| t.to_owned()));
        }
        found.habit = remembered(around, view).map(|all| habit.into_iter().chain(all).collect());
    }
    found.says = says.into_iter().map(str::to_owned).collect();
    Some(found)
}

/// Whether a text beside a button speaks of a risk: a sentence that does, or "Total: $49".
fn warns(text: &str) -> bool {
    !amounts(text).is_empty() || sentence(text) && !risks(text).is_empty()
}

/// All that is filled in, chosen or selected, which is part of what is remembered. Nothing can be if a longer
/// text is: that is something else each time.
pub(crate) fn remembered(around: &[Control], view: &View) -> Option<Vec<String>> {
    let long = around.iter().any(|a| a.secure || a.role == Role::Area && !a.value.trim().is_empty());
    let selected = view.controls.iter().filter(|c| c.selected && c.role == Role::Row);
    let set = around.iter().filter(|c| c.role != Role::Row).chain(selected);
    (!long).then(|| set.filter(|c| c.of.is_none()).filter_map(along).collect())
}

/// Whether it is something to choose with, whatever is chosen.
fn chosen(c: &Control) -> bool {
    c.tick.is_some() || c.role.counts() || c.role == Role::Popup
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
