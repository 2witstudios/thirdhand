//! What it comes to when a button is used, or a command is chosen from one.

use crate::choosing::at_once;
use crate::draft::{NEAR, SMALL, other, picture_near};
use crate::habit::habit;
use crate::hands::{App, Kind};
use crate::money::amounts;
use crate::names::{self, Answers, answers};
use crate::place::Site;
use crate::reach::MANY;
use crate::risk::{Found, Risk, blank, opens, quoted, title, told};
use crate::says::{agreed, asked_of, refused, risks, said_around, scope, sentence, statement};
use crate::view::{Control, Role, View};

/// Whether using it chooses it, or turns it on or off.
pub(crate) fn chooses(c: &Control) -> bool {
    matches!(c.role, Role::Checkbox | Role::Radio | Role::Switch)
}

/// Whether anything about it can be remembered. On a website only if it can be told
/// whose it is.
pub(crate) fn kept(c: &Control) -> bool {
    c.place.sites().iter().all(|site| matches!(site, Site::Host(_)))
}

/// What it comes to that one of these is used, whichever: all that each of them does. Where they are too many to go
/// through each with its window, whatever their names and the window speak of.
pub(crate) fn any_of(app: &App, all: &[Control], view: &View) -> Vec<Found> {
    let mut each: Vec<&Control> = Vec::new();
    for c in all {
        if each.len() <= MANY && !each.iter().any(|e| (&e.label, &e.value) == (&c.label, &c.value)) {
            each.push(c);
        }
    }
    if each.len() <= MANY && all.iter().all(|c| c.role == Role::Button) {
        return each.into_iter().filter_map(|c| used(app, c, view)).collect();
    }
    let Some(one) = all.first() else { return Vec::new() };
    let texts = said_around(app, scope(app, view, Some(one)), one, true);
    let names = all.iter().flat_map(|c| names::risks(&c.label).into_iter().chain(names::risks(&c.value)));
    let mut found: Vec<Risk> = names.chain(texts.iter().flat_map(|t| risks(t))).collect();
    found.push(Risk::Unclear);
    Found::all(found, String::new()).into_iter().collect()
}

/// A control that does something when it is used. It runs if its name is known.
pub(crate) fn used(app: &App, c: &Control, view: &View) -> Option<Found> {
    // A link says where it leads. On its own website that is looking, whatever words its name has.
    if c.role == Role::Link
        && let Some(site) = &c.leads
    {
        let here = c.place.sites().first() == Some(&site);
        if !names::deed(&c.label, here) {
            let title = format!("follow {} to {site}", title(c));
            return (!here).then(|| Found { to: vec![site.clone()], ..Found::new(Risk::Go, title) });
        }
    }
    let around = scope(app, view, Some(c));
    let dialog = around.first().is_some_and(|w| w.role == Role::Dialog);
    // What a list holds is no warning: a price in a row is what is for sale.
    let texts = said_around(app, around, c, false);
    let sentences: Vec<&str> = texts.iter().copied().filter(|t| sentence(t)).collect();
    let warnings: Vec<&str> = texts.iter().copied().filter(|t| warns(t)).collect();
    let value = c.value.trim();
    let more = !value.is_empty() && value != c.label && c.tick.is_none();
    let noun = c.role == Role::Link && (names::place(&c.label) || !names::deed(&c.label, false));
    let mut found: Vec<Risk> = if noun { Vec::new() } else { names::risks(&c.label) };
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
    // A list that is shown is a button too: in a page, or where it has a first thing to do.
    let lists = c.role == Role::MenuButton && names::views(&c.label);
    let known =
        (place || lists || names::harmless(&c.label)) && !texts.iter().any(against) && !at_once(&sentences);
    let saves = names::saves(&c.label) && !saves_more(app, view, Some(c));
    match answer {
        Some(Answers::Agrees) => {
            says = said_around(app, around, c, true);
            found.extend(agreed(&says));
            // Nobody knows what a picture says that couldn't be read.
            let at = around.iter().position(|o| o.id == c.id).unwrap_or(0);
            let near = if dialog || small { around.len() } else { NEAR };
            found.extend(picture_near(around, at, near).then_some(Risk::Unclear));
            // It agrees to what is filled in and chosen as well, and to what else has a name there: terms
            // behind a link, a recipient that is a button.
            for set in around.iter().filter(|o| o.id != c.id && (sets(o) || other(o))) {
                found.extend(risks(&set.label).into_iter().chain(risks(&set.value)));
                found.push(Risk::Unclear);
            }
        }
        Some(Answers::Refuses) => {
            let all = said_around(app, around, c, true);
            // In a dialog with something to fill in or to commit it only drops that.
            let form = dialog
                && around.iter().any(|o| {
                    o.id != c.id
                        && (o.role.writes()
                            || o.role == Role::Button
                                && (names::commits(&o.label) || !names::worded(&o.label).is_empty()))
                });
            found.extend(refused(&all, &c.label, form));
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
    if !found.is_only_unknown() && names::binds(&c.label) {
        found.risks.push(Risk::Unclear);
    }
    let shown = !(view.cut || more || agrees && says.is_empty());
    if kept(c) && shown && !at_once(&texts) && told(&c.label) {
        let what = vec![c.role.word().to_owned(), c.label.clone()];
        found.habit = habit(app, view, around, Some(c.id), what);
    }
    found.says = says.into_iter().map(str::to_owned).collect();
    Some(found)
}

/// Whether a text beside a button speaks of a risk: a sentence that does, or "Total: $49".
fn warns(text: &str) -> bool {
    !amounts(text).is_empty() || sentence(text) && !risks(text).is_empty()
}

/// Whether something is filled in, chosen or selected in it, or could have been.
fn sets(c: &Control) -> bool {
    let holds = c.role.writes() || c.role.counts() || c.role == Role::Popup;
    let chosen = c.selected && !matches!(c.role, Role::Tab | Role::Option);
    c.of.is_none() && (c.tick.is_some() || c.secure || chosen || holds && !c.value.trim().is_empty())
}

/// Why saving here is more than keeping the open document. Whatever was chosen or filled in ran because the
/// button that commits it would be judged; and the window can say what else comes of it.
pub(crate) fn saves_more(app: &App, view: &View, by: Option<&Control>) -> bool {
    let around = scope(app, view, by);
    let page = by.is_some_and(|c| c.in_page()) || app.kind == Kind::Browser;
    let itself = |c: &Control| by.is_some_and(|b| b.id == c.id && !b.role.writes());
    let beside = |c: &Control| sets(c) && c.role != Role::Area && !itself(c);
    let tells = |c: &&Control| c.role != Role::Row && !c.role.writes();
    let mut texts = around.iter().filter(tells).flat_map(|c| [c.label.as_str(), &c.value]);
    // In a large window a sentence can be about anything.
    let small = around.len() <= SMALL;
    let more = |t: &str| warns(t) || sentence(t) && (small && !statement(t) || at_once(&[t]));
    page || around.iter().any(beside) || texts.any(more)
}

/// A command from a button that opens a list of them: Share, then Mail. It is a button like any other, with
/// a name in two parts.
pub(crate) fn command(app: &App, of: &Control, option: &Control, view: &View) -> Option<Found> {
    let c = Control {
        place: if option.in_page() { option.place.clone() } else { of.place.clone() },
        ..option.clone()
    };
    let mut found = names::risks(&of.label);
    if found.is_empty() && names::sorts(&of.label) && names::risks(&option.label).is_empty() && told(&c.label)
    {
        return None;
    }
    let one = used(app, &c, view);
    let (says, habit) = one.as_ref().map_or((Vec::new(), None), |f| (f.says.clone(), f.habit.clone()));
    found.extend(one.into_iter().flat_map(|f| f.risks));
    let name = [&of.label, &option.label].map(|l| if blank(l) { "no name" } else { l });
    let mut found = Found::all(found, quoted(&name.join(" > ")))?;
    found.says = says;
    found.habit = habit.filter(|_| told(&of.label)).map(|h| h.listed(&of.label));
    Some(found)
}
