//! The question a step comes to: all that is agreed to, the sums of money first, and a number that changes
//! whenever any of it does.

use std::collections::HashSet;
use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::sync::LazyLock;

use crate::draft::{Draft, along, carries};
use crate::hands::{Action, App, Kind, Moment};
use crate::names::{leaves, on_page, pastes};
use crate::place::{Place, Site};
use crate::reach::{Cursor, Thing, cursor, reach};
use crate::risk::{Found, SHORTENED, quoted, title};
use crate::rules::Where;
use crate::says::scope;
use crate::view::{Control, Role, View};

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

/// Where a step is done: wherever anything is that it reaches. What isn't a control is where the cursor is. Without
/// a cursor it is the page that the window shows; with one that can't be seen, a page that can't be told.
pub(crate) fn places(app: &App, action: &Action, view: &View) -> Vec<Place> {
    let shown = || about(app, action, view).iter().map(|c| &c.place).find(|p| p.is_page());
    let itself = || match (action, action.control()) {
        (_, Some(c)) => view.get(c.id).unwrap_or(c).place.clone(),
        (Action::Menu(_) | Action::Keys(..), None) => match (cursor(view), shown()) {
            (Cursor::In(c), _) => c.place,
            (Cursor::Nowhere, Some(page)) => page.clone(),
            (Cursor::Unseen, Some(_)) => Place::page("", None),
            (_, None) => Place::App,
        },
        _ => Place::App,
    };
    let things = reach(app, action, view);
    let mut on: Vec<Place> = Vec::new();
    for thing in &things {
        let controls = thing.controls();
        on.extend(controls.is_empty().then(itself));
        on.extend(controls.into_iter().map(|c| c.place.clone()));
    }
    on.extend(things.is_empty().then(itself));
    let own = |p: &Place| p.sites().first().is_none_or(|s| **s == Site::Untold);
    if app.kind == Kind::Browser && on.iter().all(own) && !lets_be(action, &things, view) {
        on.extend(pages(action, view));
    }
    let mut all = Vec::new();
    for place in on {
        if !all.contains(&place) {
            all.push(place);
        }
    }
    all
}

/// The pages that a browser's own buttons, menus and keys are about: those its window shows, or if it shows none
/// those of the others.
fn pages(action: &Action, view: &View) -> Vec<Place> {
    let around = action.control().map_or(&view.controls[..], |c| view.around(c.id));
    let shown = |controls: &[Control]| {
        let mut all: Vec<Place> = Vec::new();
        for c in controls.iter().filter(|c| c.in_page()) {
            if !all.contains(&c.place) {
                all.push(c.place.clone());
            }
        }
        all.retain(|p| p.pages().len() == 1);
        all
    };
    let here = shown(around);
    if here.is_empty() { shown(&view.controls) } else { here }
}

/// Whether a browser's page has nothing to do with it: it goes somewhere else, or only moves the cursor.
fn lets_be(action: &Action, things: &[Thing], view: &View) -> bool {
    match action {
        Action::Start(_) | Action::Front | Action::Focus(_) | Action::Fold(_) => true,
        Action::Write(c, _) => !on_page(&c.label) && view.dialog(c.id).is_none(),
        Action::Keys(chord, _) if chord.commands() && matches!(&*chord.key, "t" | "n" | "w" | "l") => true,
        _ => {
            let one = |thing: &Thing| match thing {
                Thing::Address(c) => view.dialog(c.id).is_none(),
                Thing::Used(c) | Thing::Chosen(c) => c.role == Role::Tab || leaves(&c.label),
                Thing::Item(path) => path.last().is_some_and(|l| leaves(l)),
                _ => false,
            };
            !things.is_empty() && things.iter().all(one)
        }
    }
}

/// What the person reads.
pub(crate) struct Words {
    pub(crate) text: String,
    /// The part of it that says what goes along, for the receipt. Empty if nothing does.
    pub(crate) goes: String,
    /// Whether that is all there is: nothing only counted, shortened or unread.
    pub(crate) whole: bool,
}

/// What the person reads. What the step is, for whom and for how much is always in there. A long text is shortened, and
/// whatever doesn't fit is counted. `gone`: what this call filled in and the window no longer shows.
pub(crate) fn words(app: &App, action: &Action, view: &View, found: &Found, gone: &[String]) -> Words {
    let around = about(app, action, view);
    let Draft { sums, listed, set, there, mut untold, unread, picture } =
        Draft::of(app, action, view, around, found);
    let mut all = found.title.clone();
    let on: Vec<String> = places(app, action, view).iter().filter_map(Place::told).collect();
    if !on.is_empty() {
        all += &format!(" {}", on.join(" and "));
    }
    // A menu's item is done to whatever has the cursor.
    let on = if let Action::Menu(_) = action { cursor(view) } else { Cursor::Nowhere };
    if let Cursor::In(c) = &on {
        all += &format!(", with the cursor on {}", title(c));
    } else if on == Cursor::Unseen {
        all += ", with the cursor on something that isn't shown";
    }
    if !sums.is_empty() && found.title.trim_matches(['“', '”']) != sums[0] {
        all = format!("{}: {all}", sums.join(", "));
    }
    let mut room = FITS;
    // What was filled in and chosen comes before what the window says, which can be anyone's.
    let mut fit = |things: Vec<String>, always: bool| {
        let mut some = Vec::new();
        for thing in things {
            let long = thing.chars().count() + 2;
            if long > room && !(always && carries(&thing)) {
                untold += 1;
            } else {
                room = room.saturating_sub(long);
                some.push(thing);
            }
        }
        some
    };
    let set = fit(set, true);
    let says = fit(found.says.iter().map(|t| quoted(t)).collect(), false);
    let (listed, there) = (fit(listed, false), fit(there, false));
    let part = |intro: &str, some: &[String]| {
        if some.is_empty() { String::new() } else { format!(". {intro} {}", some.join(", ")) }
    };
    all += &part("The window says", &says);
    let mut tail = String::new();
    // It can be anything, so it is never only counted.
    for (intro, some) in [
        ("With", &set[..]),
        ("Filled in before and out of sight now:", gone),
        ("Couldn't be read:", &unread),
        ("In a list there:", &listed),
        ("Also there:", &there),
    ] {
        tail += &part(intro, some);
    }
    if picture {
        tail += ". Beside it is a picture that couldn't be read";
    }
    all += &tail;
    // In a receipt nothing stands before it.
    let mut goes = tail.strip_prefix(". With ").or(tail.strip_prefix(". ")).unwrap_or_default().to_owned();
    if !sums.is_empty() {
        let end = if goes.is_empty() { "" } else { ". " };
        goes += &format!("{end}Sums: {}", sums.join(", "));
    }
    if untold > 0 {
        all += &format!(". {untold} more in the window not told here: look there before you say yes");
        goes += &format!(". {untold} more not told here");
    }
    if view.cut {
        all += ". The window has more in it than could be read";
        goes += ". The window has more in it than could be read";
    }
    let read = !picture && unread.is_empty() && !view.cut && on != Cursor::Unseen;
    let whole = read && untold == 0 && !all.contains(SHORTENED);
    Words { text: all, goes, whole }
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
    pub(crate) fn of(
        app: &App,
        action: &Action,
        view: &View,
        found: &Found,
        gone: &[String],
        at: Moment,
    ) -> Exactly {
        let mut all = KEYS.build_hasher();
        let mut clocks = Vec::new();
        (app.run, &app.key, &found.risks, &found.title, view.cut, gone).hash(&mut all);
        found.says.iter().for_each(|text| text.hash(&mut all));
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
        places(app, action, view).hash(&mut all);
        let says: HashSet<&str> = found.says.iter().map(String::as_str).collect();
        for c in view.controls.iter().filter(|c| c.selected && c.role == Role::Row) {
            (c.id, &c.label).hash(&mut all);
        }
        for c in around {
            // A time that is part of what is asked has to stay as it is.
            let told = says.contains(c.value.as_str()) || along(c).is_some();
            let time = if c.role == Role::Text && !told { clock(&c.value) } else { None };
            clocks.extend(time);
            let value = if time.is_some() { "a clock" } else { &c.value };
            // An option can be another each time its list is shown, and says the same.
            let id = c.of.is_none().then_some(c.id);
            (id, &c.label, value, c.tick.map(|t| t as u8), c.selected, c.secure, &c.place).hash(&mut all);
        }
        Exactly { all: all.finish(), clocks, at }
    }

    /// For being somewhere, which is about nothing else.
    pub(crate) fn place(app: &App, place: &Where) -> Exactly {
        let all = KEYS.hash_one((app.run, &app.key, place));
        Exactly { all, clocks: Vec::new(), at: Moment::default() }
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
pub(crate) struct Clock {
    /// In seconds.
    at: u64,
    /// Whether it says which half of the day.
    half: bool,
}

/// The time of day, if that is all it says.
pub(crate) fn clock(text: &str) -> Option<Clock> {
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
