//! The question a step comes to: all that is agreed to, the sums of money first, and a number that changes
//! whenever any of it does.

use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::sync::LazyLock;

use crate::hands::{Action, App, Moment};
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

/// All that was judged: whatever differs, something else would be agreed to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Exactly {
    all: u64,
    /// What the clocks showed, in seconds, and when that was.
    clocks: Vec<u64>,
    at: Moment,
}

impl Exactly {
    pub(crate) fn of(app: &App, action: &Action, view: &View, found: &Found, at: Moment) -> Exactly {
        let mut all = KEYS.build_hasher();
        let mut clocks = Vec::new();
        (app.run, &app.key, &found.risks, &found.title, &found.says).hash(&mut all);
        action.control().map(|c| c.id).hash(&mut all);
        match action {
            Action::Pick { option, .. } => option.id.hash(&mut all),
            Action::Menu(item) => item.path.hash(&mut all),
            Action::Keys(chord, _) => (chord.to_string(), view.focus, view.default).hash(&mut all),
            _ => {}
        }
        for c in about(app, action, view) {
            let time = if c.role == Role::Text { clock(&c.value) } else { None };
            clocks.extend(time);
            let value = if time.is_some() { "a clock" } else { &c.value };
            (c.id, &c.label, value, c.tick.map(|t| t as u8), c.selected, c.secure).hash(&mut all);
        }
        Exactly { all: all.finish(), clocks, at }
    }

    /// Whether this is what it came to by now. A clock goes on, and no further than time does.
    pub(crate) fn still(&self, now: &Exactly) -> bool {
        let passed = now.at.since(self.at).as_secs() + 60;
        let near = |(a, b): (&u64, &u64)| {
            let off = a.abs_diff(*b) % HALF_A_DAY;
            off.min(HALF_A_DAY - off) <= passed
        };
        self.all == now.all && self.clocks.iter().zip(&now.clocks).all(near)
    }
}

/// After twelve hours a clock can show the same again.
const HALF_A_DAY: u64 = 12 * 60 * 60;

/// The time of day in seconds, if that is all it says.
fn clock(text: &str) -> Option<u64> {
    let digits = text.trim().trim_end_matches([' ', '.', 'A', 'P', 'M', 'a', 'p', 'm']);
    let parts: Vec<u64> = digits.split(':').map(str::parse).collect::<Result<_, _>>().ok()?;
    match parts[..] {
        [h @ 0..24, m @ 0..60] => Some((h * 60 + m) * 60),
        [h @ 0..24, m @ 0..60, s @ 0..60] => Some((h * 60 + m) * 60 + s),
        _ => None,
    }
}
