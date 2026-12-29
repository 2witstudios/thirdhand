//! Choosing: a row, an option, a checkbox, a switch, a number. It runs if something in the same window still
//! has to commit it, since that is judged and shows what was chosen. Where nothing does, it counts at once,
//! and is like a button: known, or asked.

use crate::close;
use crate::deeds::acts;
use crate::found::Found;
use crate::habit::{Habit, habit};
use crate::hands::App;
use crate::known::{APPLIES, AT_ONCE, SORTS, STYLES};
use crate::letters::{readable, spaced};
use crate::money::amounts;
use crate::names::{self, Answers, answers};
use crate::risk::{Risk, blank, legible, quoted, title, told};
use crate::says::{question, risks, said_around, scope, sentence};
use crate::set::listed;
use crate::using::{keeps, kept, used};
use crate::view::{Control, Role, Tick, View};

/// Whether something in its window still has to commit what is chosen with this: a button that commits beside
/// one that cancels, in a dialog or an app's own window. There "Apply" says as much by itself, and "Save"
/// doesn't, which may be for something else. A page is too large and too many things for either, and a switch
/// counts at once anywhere but in a dialog. What is in a window inside this one is about that one.
fn waits(c: &Control, view: &View) -> bool {
    let around = view.own(c.id);
    let own = |b: &Control| b.role == Role::Button && b.place == c.place;
    let button = |is: &dyn Fn(&str) -> bool| around.iter().any(|b| own(b) && is(&b.label));
    let dialog = around.first().is_some_and(|w| w.role == Role::Dialog);
    let whole = dialog || !c.in_page() && c.role != Role::Switch;
    let cancels = || button(&|l| answers(l) == Some(Answers::Refuses));
    whole && button(&names::commits) && cancels() || whole && !dialog && button(&|l| APPLIES.names(l))
}

/// One among others, or a number: this one, if it is known.
pub(crate) fn choice(app: &App, c: &Control, to: Option<f64>, view: &View) -> Option<Found> {
    let around = scope(app, view, Some(c));
    let texts = said_around(app, around, c, true);
    let to = to.map(|n| format!("to {n}"));
    let name = match c.tick {
        _ if to.is_some() => format!("set {} {}", title(c), to.as_deref().unwrap_or("")),
        Some(Tick::On) if c.role != Role::Radio => format!("turn off {}", title(c)),
        Some(_) if c.role != Role::Radio => format!("turn on {}", title(c)),
        _ => title(c),
    };
    if blank(&c.label) {
        return Some(Found::new(Risk::Unread, name));
    }
    let mut found = names::risks(&c.label);
    let known = matches!(c.role, Role::Checkbox | Role::Radio) && STYLES.names(&c.label);
    if found.is_empty()
        && !c.role.unfolds()
        && (at_once(&texts) || view.lacks(around) || !known && !waits(c, view))
    {
        found.push(Risk::Unclear);
    }
    found.extend(
        (!found.is_empty() && (close::unread(view, around, c) || !told(&c.label))).then_some(Risk::Unread),
    );
    let mut found = with(&texts, Found::all(found, name))?;
    if !at_once(&texts) && told(&c.label) {
        let state = c.tick.map(|t| if t == Tick::On { "off" } else { "on" });
        let what = [Some(c.role.word()), Some(c.label.as_str()), state, to.as_deref()];
        found.habit = remember(app, c, view, what.into_iter().flatten());
    }
    Some(found)
}

/// A row in a list. In a list that shows which one is chosen, a click only chooses another. Another list in the
/// window says nothing of this one. A launcher shows that too, but there the cursor stays in the field.
pub(crate) fn row(app: &App, c: &Control, view: &View) -> Option<Found> {
    let few = |l: &str| spaced(&readable(l)).split_whitespace().count() <= 4;
    // What is in a long one was written by anyone: no name of something to do, and its price only a price.
    if c.role == Role::Row && !blank(&c.label) && !few(&c.label) {
        return None;
    }
    let mut found = names::worded(&c.label);
    let list = view.list(c.id).iter().any(|r| r.role == Role::Row && r.selected);
    let typing = view.focus.and_then(|f| view.get(f)).is_some_and(|f| f.role.writes());
    if found.is_empty() && (blank(&c.label) || !list || typing) {
        found.push(Risk::Unclear);
    }
    found.extend((!found.is_empty() && keeps(c)).then_some(Risk::Keep));
    found.extend((!found.is_empty() && !legible(c)).then_some(Risk::Unread));
    let mut found = Found::all(found, title(c))?;
    if told(&c.label) {
        found.habit = remember(app, c, view, ["row", &c.label].into_iter());
    }
    Some(found)
}

/// Opening something in a list or a picture of it: that can ring somebody, or run it.
pub(crate) fn opened(app: &App, c: &Control, view: &View) -> Option<Found> {
    let mut found = names::worded(if blank(&c.label) { &c.value } else { &c.label });
    found.extend(keeps(c).then_some(Risk::Keep));
    if found.iter().all(|r| *r == Risk::Keep) {
        found.push(Risk::Unclear);
    }
    found.extend((!legible(c)).then_some(Risk::Unread));
    let mut found = Found::all(found, format!("open {}", title(c)))?;
    if told(&c.label) {
        found.habit = remember(app, c, view, ["open", c.role.word(), &c.label].into_iter());
    }
    Some(found)
}

/// One of a list. Its own name says nothing: "Close" is a state of a ticket, and "Plus" a plan.
pub(crate) fn pick(app: &App, of: &Control, option: &Control, view: &View) -> Option<Found> {
    if blank(&option.label) {
        return Some(Found::new(Risk::Unread, "an option with no name"));
    }
    let around = scope(app, view, Some(of));
    let texts = said_around(app, around, of, true);
    let mut found = names::risks(&option.label);
    found.extend(names::risks(listed(&of.label, &option.label)));
    let known = called(of, view).is_some_and(names::views);
    if found.is_empty() && (at_once(&texts) || view.lacks(around) || !known && !waits(of, view)) {
        found.push(Risk::Unclear);
    }
    let read = !close::unread(view, around, of) && told(&option.label) && called(of, view).is_some_and(told);
    found.extend((!found.is_empty() && !read).then_some(Risk::Unread));
    let shows = if blank(&of.value) { "" } else { &format!(" that shows {}", quoted(of.value.trim())) };
    let unnamed = blank(&of.label).then(|| format!(" in a list with no name{shows}"));
    let name = unnamed.unwrap_or_else(|| format!(" for {}", quoted(&of.label)));
    let mut found = with(&texts, Found::all(found, format!("{}{name}", quoted(&option.label))))?;
    if !at_once(&texts) && told(&option.label) && told(&of.label) {
        found.habit = remember(app, of, view, ["option", &of.label, &option.label].into_iter());
    }
    Some(found)
}

/// What a list is called: by its own name, or by the words right before it if it has none.
pub(crate) fn called<'v>(of: &'v Control, view: &'v View) -> Option<&'v str> {
    if !blank(&of.label) {
        return Some(&of.label);
    }
    let at = view.controls.iter().position(|c| c.id == of.id)?;
    let before = view.controls[..at].last().filter(|c| c.role == Role::Text);
    before.map(Control::words)
}

/// What to keep of a choice that needn't be asked again: what it is, and what is around it.
fn remember<'a>(app: &App, c: &Control, view: &View, what: impl Iterator<Item = &'a str>) -> Option<Habit> {
    let around = scope(app, view, Some(c));
    kept(c).then(|| habit(app, view, around, Some(c.id), what.map(str::to_owned).collect()))?
}

fn with(texts: &[&str], found: Option<Found>) -> Option<Found> {
    let mut found = found?;
    // What it says of cookies is no part of this.
    let about = |t: &str| at_once(&[t]) || question(t) || !risks(t).is_empty() || !amounts(t).is_empty();
    found.says = texts.iter().filter(|t| sentence(t) && about(t)).map(|t| (*t).to_owned()).collect();
    Some(found)
}

/// Whether a window says that something counts at once.
pub(crate) fn at_once(texts: &[&str]) -> bool {
    texts.iter().map(|t| spaced(&readable(t))).any(|w| AT_ONCE.has(&w))
}

/// A command from a button that opens a list of them: Share, then Mail. It is a button like any other, with
/// a name in two parts.
pub(crate) fn command(app: &App, of: &Control, option: &Control, view: &View) -> Option<Found> {
    let c = Control {
        place: if option.in_page() { option.place.clone() } else { of.place.clone() },
        ..option.clone()
    };
    let mut found = names::risks(&of.label);
    if found.is_empty()
        && SORTS.names(&of.label)
        && names::risks(&option.label).is_empty()
        && !acts(&option.label)
        && told(&c.label)
    {
        return None;
    }
    let one = used(app, &c, view);
    let (says, habit) = one.as_ref().map_or((Vec::new(), None), |f| (f.says.clone(), f.habit.clone()));
    found.extend(one.into_iter().flat_map(|f| f.risks));
    found.extend((!found.is_empty() && !told(&of.label)).then_some(Risk::Unread));
    let name = [&of.label, &option.label].map(|l| if blank(l) { "no name" } else { l });
    let mut found = Found::all(found, quoted(&name.join(" > ")))?;
    found.says = says;
    found.habit = habit.filter(|_| told(&of.label)).map(|h| h.listed(&of.label));
    Some(found)
}
