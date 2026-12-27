//! The question a step comes to: all that is agreed to, the sums of money first, and a number that changes
//! whenever any of it does.

use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::sync::LazyLock;

use crate::hands::{Action, App, Moment};
use crate::names::{amounts, pastes};
use crate::reach::{Cursor, cursor};
use crate::risk::{Found, Risk, quoted};
use crate::says::{scope, sentence};
use crate::view::{Control, Role, Tick, View};

/// Different each time the engine starts, so nobody can prepare two windows that get the same number.
static KEYS: LazyLock<RandomState> = LazyLock::new(RandomState::new);

/// About how much of what goes along fits in a question, in characters. The name and the sums always do.
const FITS: usize = 700;
/// How many sums of money are told.
const MANY: usize = 12;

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
    let goes: Vec<String> =
        if action.commits() { around.iter().filter_map(along).collect() } else { Vec::new() };
    // What a list holds was written by anyone, and is no part of this unless it is selected.
    let tells = |c: &&Control| !c.role.writes() && c.role != Role::Row;
    let texts = || around.iter().filter(tells).flat_map(|c| [&c.label, &c.value]);
    let mut all = found.title.clone();
    // A step that only goes somewhere or opens a file isn't about the window.
    let here = action.commits() && !matches!(found.risks[..], [Risk::Go | Risk::Open]);
    let mut sums: Vec<String> = Vec::new();
    let window = texts().filter(|_| here);
    for text in [&found.title].into_iter().chain(&found.says).chain(&goes).chain(window) {
        for sum in amounts(text) {
            if !sums.contains(&sum) {
                sums.push(sum);
            }
        }
        if sums.len() > MANY {
            break;
        }
    }
    if sums.len() > MANY {
        sums.truncate(MANY);
        sums.push("and more sums".to_owned());
    }
    if !sums.is_empty() && all.trim_matches(['“', '”']) != sums[0] {
        all = format!("{}: {all}", sums.join(", "));
    }
    // Whatever is said in a sentence and isn't told here.
    let told =
        |t: &str| found.says.iter().any(|s| s == t) || found.title.contains(&quoted(t)) || t == app.name;
    let mut left_out = texts().filter(|t| here && sentence(t) && !told(t)).count();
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
    add("With", goes);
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
        (app.run, &app.key, &found.risks, &found.title).hash(&mut all);
        for text in &found.says {
            if clock(text).is_some() { "a clock" } else { text }.hash(&mut all);
        }
        action.control().map(|c| c.id).hash(&mut all);
        match action {
            Action::Pick { option, .. } => option.label.hash(&mut all),
            // It is done to whatever has the cursor.
            Action::Menu(item) => (&item.path, view.focus).hash(&mut all),
            Action::Press(c) if pastes(&c.label) => view.focus.hash(&mut all),
            Action::Keys(chord, _) => (chord.to_string(), view.focus, view.default).hash(&mut all),
            _ => {}
        }
        for c in about(app, action, view) {
            let time = if c.role == Role::Text { clock(&c.value) } else { None };
            clocks.extend(time);
            let value = if time.is_some() { "a clock" } else { &c.value };
            // An option can be another each time its list is shown, and says the same.
            let id = c.of.is_none().then_some(c.id);
            (id, &c.label, value, c.tick.map(|t| t as u8), c.selected, c.secure).hash(&mut all);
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
