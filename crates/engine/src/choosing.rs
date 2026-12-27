//! Choosing: a row, an option, a checkbox, a switch, a number. It runs if something in the same window still
//! has to commit it, since that is judged and shows what was chosen. Where nothing does, it counts at once,
//! and is like a button: known, or asked.

use crate::hands::App;
use crate::known::{AT_ONCE, AT_ONCE_UNSPACED};
use crate::letters::{readable, spaced};
use crate::names::{self, Answers, answers};
use crate::risk::{Found, Risk, blank, quoted, title, told};
use crate::says::{said_around, scope, sentence};
use crate::using::kept;
use crate::view::{Control, Role, Tick, View};

/// Whether something in its window still has to commit what is chosen with this. In a dialog that is a button
/// that commits beside one that cancels. In an app's own window "Apply" says as much by itself; a page is too
/// large and too many things for that, and a switch counts at once anywhere else.
fn waits(c: &Control, view: &View) -> bool {
    let around = view.around(c.id);
    let button = |is: &dyn Fn(&str) -> bool| around.iter().any(|b| b.role == Role::Button && is(&b.label));
    let dialog = around.first().is_some_and(|w| w.role == Role::Dialog);
    let cancels = button(&|l| answers(l) == Some(Answers::Refuses));
    if dialog && cancels {
        button(&commits)
    } else {
        !c.page && c.role != Role::Switch && button(&names::applies)
    }
}

/// Whether a button of this name does something with what is in its window.
pub(crate) fn commits(label: &str) -> bool {
    names::applies(label) || names::agrees(label) || !names::worded(label).is_empty()
}

/// One among others, or a number.
pub(crate) fn choice(app: &App, c: &Control, view: &View) -> Option<Found> {
    let texts = said_around(app, scope(app, view, Some(c)), c, true);
    let name = match c.tick {
        Some(Tick::On) if c.role != Role::Radio => format!("turn off {}", title(c)),
        Some(_) if c.role != Role::Radio => format!("turn on {}", title(c)),
        _ => title(c),
    };
    if blank(&c.label) {
        return Some(Found::new(Risk::Unclear, name));
    }
    let mut found = names::risks(&c.label);
    // Going to a tab or opening a list only shows it.
    let shows = matches!(c.role, Role::Tab | Role::Disclosure) || c.role.unfolds();
    let known = c.role != Role::Switch && !c.role.counts() && names::known(&c.label);
    if found.is_empty() && !shows && (at_once(&texts) || view.cut || !known && !waits(c, view)) {
        found.push(Risk::Unclear);
    }
    let mut found = with(&texts, Found::all(found, name))?;
    if found.risks == [Risk::Unclear] && !view.cut && !at_once(&texts) && told(&c.label) {
        let state = c.tick.map(|t| if t == Tick::On { "off" } else { "on" });
        let what = [Some(c.role.word()), Some(c.label.as_str()), state].into_iter().flatten();
        found.habit = habit(app, c, view, what);
    }
    Some(found)
}

/// A row in a list. In a list that shows which one is chosen, a click only chooses another. A launcher shows
/// that too, but there the cursor stays in the field.
pub(crate) fn row(app: &App, c: &Control, view: &View) -> Option<Found> {
    let few = |l: &str| spaced(&readable(l)).split_whitespace().count() <= 4;
    // What is in a long one was written by anyone: no name of something to do, and its price only a price.
    if !blank(&c.label) && !few(&c.label) {
        return None;
    }
    let mut found = names::worded(&c.label);
    let list = view.around(c.id).iter().any(|r| r.role == Role::Row && r.selected);
    let typing = view.focus.and_then(|f| view.get(f)).is_some_and(|f| f.role.writes());
    if found.is_empty() && (blank(&c.label) || !list || typing) {
        found.push(Risk::Unclear);
    }
    let mut found = Found::all(found, title(c))?;
    if found.risks == [Risk::Unclear] && told(&c.label) {
        found.habit = habit(app, c, view, ["row", &c.label].into_iter());
    }
    Some(found)
}

/// Opening something in a list or a picture of it: that can ring somebody, or run it.
pub(crate) fn opened(app: &App, c: &Control, view: &View) -> Option<Found> {
    let mut found = names::worded(&c.label);
    if found.is_empty() {
        found.push(Risk::Unclear);
    }
    let mut found = Found::all(found, format!("open {}", title(c)))?;
    if found.risks == [Risk::Unclear] && told(&c.label) {
        found.habit = habit(app, c, view, ["open", c.role.word(), &c.label].into_iter());
    }
    Some(found)
}

pub(crate) fn pick(app: &App, of: &Control, option: &Control, view: &View) -> Option<Found> {
    if blank(&option.label) {
        return Some(Found::new(Risk::Unclear, "an option with no name"));
    }
    let texts = said_around(app, scope(app, view, Some(of)), of, true);
    let mut found = names::risks(&option.label);
    found.extend(names::risks(&of.label));
    let known = names::known(&option.label) || called(of, view).iter().any(|l| names::views(l));
    if found.is_empty() && (at_once(&texts) || view.cut || !known && !waits(of, view)) {
        found.push(Risk::Unclear);
    }
    let name = if blank(&of.label) { String::new() } else { format!(" for {}", quoted(&of.label)) };
    let mut found = with(&texts, Found::all(found, format!("{}{name}", quoted(&option.label))))?;
    if found.risks == [Risk::Unclear]
        && !view.cut
        && !at_once(&texts)
        && told(&option.label)
        && told(&of.label)
    {
        found.habit = habit(app, of, view, ["option", &of.label, &option.label].into_iter());
    }
    Some(found)
}

/// What a list is called: by its own name, or by the words right before it if it has none.
fn called<'v>(of: &'v Control, view: &'v View) -> Vec<&'v str> {
    if !blank(&of.label) {
        return vec![&of.label];
    }
    let at = view.controls.iter().position(|c| c.id == of.id).unwrap_or(0);
    let before = view.controls[..at].iter().rev().take_while(|c| c.role == Role::Text).take(2);
    before.map(Control::words).collect()
}

/// What to keep of a choice that needn't be asked again: where it is, and what it is.
fn habit<'a>(
    app: &App,
    c: &Control,
    view: &View,
    what: impl Iterator<Item = &'a str>,
) -> Option<Vec<String>> {
    if !kept(c) {
        return None;
    }
    let around = view.around(c.id).first().filter(|w| w.id != c.id && w.role == Role::Dialog);
    let place = around.map(|w| w.label.clone());
    Some([app.key.clone()].into_iter().chain(what.map(str::to_owned)).chain(place).collect())
}

fn with(texts: &[&str], found: Option<Found>) -> Option<Found> {
    let mut found = found?;
    found.says = texts.iter().filter(|t| sentence(t)).map(|t| (*t).to_owned()).collect();
    Some(found)
}

/// Whether a window says that something counts at once.
pub(crate) fn at_once(texts: &[&str]) -> bool {
    texts.iter().map(|t| spaced(&readable(t))).any(|w| AT_ONCE.has(&w) || AT_ONCE_UNSPACED.holds(&w))
}
