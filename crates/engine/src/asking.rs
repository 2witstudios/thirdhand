//! The question a step comes to: all that is agreed to, the sums of money first, and a number that changes
//! whenever any of it does.

use std::collections::HashSet;
use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::sync::LazyLock;

use crate::hands::{Action, App, Moment};
use crate::names::{self, amounts, answers, pastes};
use crate::reach::{Cursor, cursor};
use crate::risk::{Found, Risk, blank, quoted};
use crate::says::{scope, sentence};
use crate::view::{Control, Id, Role, Tick, View};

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
    // What is selected behind a dialog is what the dialog is about.
    let behind = view.controls.iter().filter(|c| c.selected && c.role == Role::Row && !around.contains(c));
    let goes: Vec<String> =
        if action.commits() { around.iter().chain(behind).filter_map(along).collect() } else { Vec::new() };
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
    let says: HashSet<&str> = found.says.iter().map(String::as_str).collect();
    let told = |t: &str| says.contains(t) || found.title.contains(&quoted(t)) || t == app.name;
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
    let subject = action.control().map(|c| c.id);
    if here {
        // Recipients and attachments are often small buttons.
        let small = around.len() <= SMALL;
        let others = around.iter().filter(|c| Some(c.id) != subject && c.of.is_none() && other(c));
        let (told, rest): (Vec<_>, Vec<_>) = others.partition(|c| small || carries(&c.label));
        add("Also there:", told.into_iter().map(|c| quoted(&c.label)).collect());
        left_out += rest.len();
    }
    if here && subject.is_some_and(|id| picture_near(around, id)) {
        all += ". Beside it is a picture that couldn't be read";
    }
    if left_out > 0 {
        all += &format!(". {left_out} more in the window not told here: look there before you say yes");
    }
    if view.cut {
        all += ". The window has more in it than could be read";
    }
    all
}

/// How many controls a window has at most when it is about one thing.
const SMALL: usize = 40;

/// Whether it is a button or the like whose name isn't one that buttons have everywhere.
fn other(c: &Control) -> bool {
    matches!(c.role, Role::Button | Role::Link | Role::Image)
        && !blank(&c.label)
        && !names::known(&c.label)
        && answers(&c.label).is_none()
        && !names::agrees(&c.label)
}

/// Whether a name is one of somebody or something that goes along: an address or a file.
fn carries(label: &str) -> bool {
    label.contains('@') || names::file(label)
}

/// Whether a picture without a name stands within a few places of it.
fn picture_near(around: &[Control], id: Id) -> bool {
    let Some(at) = around.iter().position(|c| c.id == id) else { return false };
    let near = &around[at.saturating_sub(5)..around.len().min(at + 6)];
    near.iter().any(|c| c.role == Role::Image && c.id != id && blank(&c.label) && blank(&c.value))
}

/// What a control says that goes along with a step: what is chosen, filled in or ticked.
pub(crate) fn along(c: &Control) -> Option<String> {
    let name = quoted(if c.label.trim().is_empty() { &c.value } else { &c.label });
    if c.secure {
        None
    } else if c.selected && !matches!(c.role, Role::Tab | Role::Option) {
        Some(format!("{name} selected"))
    } else if c.tick == Some(Tick::On) {
        Some(format!("{name} on"))
    } else if c.tick.is_some() && c.role != Role::Radio {
        Some(format!("{name} off"))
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
    clocks: Vec<Clock>,
    at: Moment,
}

impl Exactly {
    pub(crate) fn of(app: &App, action: &Action, view: &View, found: &Found, at: Moment) -> Exactly {
        let mut all = KEYS.build_hasher();
        let mut clocks = Vec::new();
        (app.run, &app.key, &found.risks, &found.title).hash(&mut all);
        for text in &found.says {
            text.hash(&mut all);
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
        let around = about(app, action, view);
        let says: HashSet<&str> = found.says.iter().map(String::as_str).collect();
        for c in view.controls.iter().filter(|c| c.selected && c.role == Role::Row) {
            (c.id, &c.label).hash(&mut all);
        }
        for c in around {
            // A time that is part of what is asked has to stay as it is.
            let told = says.contains(c.value.as_str());
            let time = if c.role == Role::Text && !told { clock(&c.value) } else { None };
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
        let near = |(a, b): (&Clock, &Clock)| {
            // Without "am" or "pm" it may show the same again after half a day.
            let round = if a.half || b.half { A_DAY } else { A_DAY / 2 };
            a.half == b.half && (b.at + A_DAY - a.at) % round <= passed
        };
        self.all == now.all && self.clocks.iter().zip(&now.clocks).all(near)
    }
}

const A_DAY: u64 = 24 * 60 * 60;

/// A time of day.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Clock {
    /// In seconds.
    at: u64,
    /// Whether it says which half of the day.
    half: bool,
}

/// The time of day, if that is all it says.
fn clock(text: &str) -> Option<Clock> {
    let digits = text.trim().trim_end_matches([' ', '.', 'A', 'P', 'M', 'a', 'p', 'm']);
    // "5:1" is odds, or a score.
    if digits.split(':').skip(1).any(|p| p.len() != 2) {
        return None;
    }
    let half = text.trim()[digits.len()..].to_lowercase();
    let parts: Vec<u64> = digits.split(':').map(str::parse).collect::<Result<_, _>>().ok()?;
    let (h, m, s) = match parts[..] {
        [h @ 0..24, m @ 0..60] => (h, m, 0),
        [h @ 0..24, m @ 0..60, s @ 0..60] => (h, m, s),
        _ => return None,
    };
    let h = match () {
        () if half.contains('p') && h < 12 => h + 12,
        () if half.contains('a') && h == 12 => 0,
        () => h,
    };
    Some(Clock { at: (h * 60 + m) * 60 + s, half: !half.trim().is_empty() })
}
