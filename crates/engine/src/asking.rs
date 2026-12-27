//! The question a step comes to: all that is agreed to, the sums of money first, and a number that changes
//! whenever any of it does.

use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::sync::LazyLock;

use crate::hands::{Action, App};
use crate::names::amounts;
use crate::reach::{Cursor, cursor};
use crate::risk::{Found, quoted};
use crate::says::scope;
use crate::view::{Control, Role, Tick, View};

/// Different each time the engine starts, so nobody can prepare two windows that get the same number.
static KEYS: LazyLock<RandomState> = LazyLock::new(RandomState::new);

/// About how much of what goes along fits in a question, in characters. The name and the sums always do.
const FITS: usize = 700;

/// The controls that a step is about: those of its window.
fn about<'v>(app: &App, action: &Action, view: &'v View) -> &'v [Control] {
    let at = match action {
        Action::Menu(_) | Action::Keys(..) => match cursor(view) {
            Cursor::In(c) => Some(c),
            _ => None,
        },
        a => a.control().cloned(),
    };
    scope(app, view, at.as_ref())
}

/// What the person reads. Whatever doesn't fit is said not to; nothing is cut in the middle.
pub(crate) fn words(app: &App, action: &Action, view: &View, found: &Found) -> String {
    let around = about(app, action, view);
    let mut all = found.title.clone();
    let mut sums: Vec<String> = amounts(&found.title);
    for text in &found.says {
        sums.extend(amounts(text).into_iter().filter(|s| !sums.contains(s)).collect::<Vec<_>>());
    }
    if !sums.is_empty() && all.chars().count() > sums.iter().map(|s| s.chars().count()).sum::<usize>() + 2 {
        all = format!("{}: {all}", sums.join(", "));
    }
    let mut left_out = 0;
    let mut room = FITS;
    let mut add = |intro: &str, things: Vec<String>| {
        let mut some = Vec::new();
        for thing in things {
            let long = thing.chars().count() + 2;
            if long > room {
                left_out += 1;
            } else {
                room -= long;
                some.push(thing);
            }
        }
        if !some.is_empty() {
            all += &format!(". {intro} {}", some.join(", "));
        }
    };
    add("The window says", found.says.iter().map(|t| quoted(t)).collect());
    if action.commits() {
        add("With", around.iter().filter_map(along).collect());
    }
    if left_out > 0 {
        all += &format!(". {left_out} more in the window don't fit here: look there before you say yes");
    }
    if view.cut {
        all += ". The window has more in it than could be read";
    }
    all
}

/// What a control says that goes along with a step: what is chosen, filled in or ticked.
fn along(c: &Control) -> Option<String> {
    let name = quoted(if c.label.trim().is_empty() { &c.value } else { &c.label });
    if c.secure {
        None
    } else if c.selected && !matches!(c.role, Role::Tab | Role::Option) {
        Some(format!("{name} selected"))
    } else if c.tick == Some(Tick::On) {
        Some(format!("{name} on"))
    } else {
        let set = c.role.writes() || c.role.counts() || c.role == Role::Popup;
        (set && !c.value.trim().is_empty()).then(|| format!("{}: {}", quoted(&c.label), quoted(&c.value)))
    }
}

/// A number for all that was judged: another one means that something else would be agreed to.
pub(crate) fn exactly(app: &App, action: &Action, view: &View, found: &Found) -> u64 {
    let mut all = KEYS.build_hasher();
    (app.run, &app.key, &found.risks, &found.title, &found.says).hash(&mut all);
    action.control().map(|c| c.id).hash(&mut all);
    match action {
        Action::Pick { option, .. } => option.id.hash(&mut all),
        Action::Menu(item) => item.path.hash(&mut all),
        Action::Keys(chord, _) => (chord.to_string(), view.focus, view.default).hash(&mut all),
        _ => {}
    }
    for c in about(app, action, view) {
        // A clock goes on.
        let words = [&c.label, &c.value].map(|t| if clock(t) { "" } else { t });
        (c.id, words, c.tick.map(|t| t as u8), c.selected, c.secure).hash(&mut all);
    }
    all.finish()
}

fn clock(text: &str) -> bool {
    text.contains(':') && text.chars().all(|c| c.is_ascii_digit() || " :.APMapm".contains(c))
}
