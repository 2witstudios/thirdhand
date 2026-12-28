//! Everything an action can reach. The one place that knows what a click, a key or a menu comes to, so
//! that two ways to the same thing are judged alike.

use crate::chord::Chord;
use crate::done_on::puts;
use crate::hands::{Action, App, Kind};
use crate::known::{ON_PAGE, PAPER, SEARCHES};
use crate::names::{Answers, answers, file, formula, pastes};
use crate::own::asked;
use crate::says::{question, scope};
use crate::set::chosen_by;
use crate::view::{Control, Role, View};

/// One thing that an action comes to, as the window shows it now.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Thing {
    /// A control is used, as a click does.
    Used(Control),
    /// One among others is chosen or shown: a row, a tab, a list.
    Chosen(Control),
    /// It is opened, as a double click does.
    Opened(Control),
    /// Its number changes, to this one if that can be told.
    Set(Control, Option<f64>),
    /// A command is chosen from a button that lists them.
    Command { of: Control, option: Control },
    /// One of its options is picked.
    Picked { of: Control, option: Control },
    /// An item of the menu bar, by its whole path.
    Item(Vec<String>),
    /// Text goes in, or out.
    Written(Cursor),
    /// What is in the field may be sent off, or in a window without one whatever Return does there. In a page that is
    /// what one of these buttons does.
    Sent(Option<Control>, Vec<Control>),
    /// One of these is used or chosen, and nothing says which. In our own words.
    OneOf(Vec<Control>, &'static str),
    /// The browser goes to the address in this field.
    Address(Control),
    /// Whatever is selected goes.
    Removed(Vec<Control>),
    /// A file is opened.
    File(String),
    /// A formula is written, which can ask an address.
    Formula(String),
    /// It can't be told. In our own words.
    Dark(&'static str),
    /// What it is done to isn't shown, so nobody could read it. In our own words.
    Hidden(&'static str),
}

/// Where typed text goes.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Cursor {
    In(Control),
    /// Somewhere that isn't shown, or the platform can't tell.
    Unseen,
    Nowhere,
}

impl Thing {
    /// The controls it is done to, if it is to any.
    pub(crate) fn controls(&self) -> Vec<&Control> {
        match self {
            Thing::Used(c) | Thing::Chosen(c) | Thing::Opened(c) | Thing::Address(c) | Thing::Set(c, _) => {
                vec![c]
            }
            Thing::Written(Cursor::In(c)) => vec![c],
            Thing::Sent(field, buttons) => field.iter().chain(buttons).collect(),
            Thing::OneOf(all, _) => all.iter().collect(),
            Thing::Picked { of, option } | Thing::Command { of, option } => vec![of, option],
            Thing::Removed(all) => all.iter().collect(),
            _ => Vec::new(),
        }
    }
}

/// Keys that do no harm with cmd or ctrl when no menu says what they stand for.
const TAME: &str = "scazfnp";
/// The same in a browser, whose keys are its own.
const TAME_BROWSER: &str = "scazfnpgtlr+-=0123";
/// The same with the cursor in a text field.
const TAME_WRITING: &str = "scazfnpbiu";
const MOVES: [&str; 8] = ["left", "right", "up", "down", "home", "end", "pageup", "pagedown"];

/// More than this many of a kind aren't told apart: each would have to be judged by the whole window.
pub(crate) const MANY: usize = 12;

/// Everything this action can reach. Nothing for one that only moves the cursor or shows something.
pub(crate) fn reach(app: &App, action: &Action, view: &View) -> Vec<Thing> {
    let mut all = reached(app, action, view);
    // What a browser offers of its own, outside the page, are addresses to go to.
    if app.kind == Kind::Browser {
        for thing in &mut all {
            let leads = match thing {
                Thing::Chosen(c) | Thing::Opened(c) if c.role == Role::Row && !c.in_page() => {
                    let dialog = view.dialog(c.id).is_some();
                    // A file, for the page that asked for one.
                    if dialog && file(&c.label) {
                        continue;
                    }
                    c.clone()
                }
                Thing::Picked { of, option } if of.role.writes() && !of.in_page() => option.clone(),
                _ => continue,
            };
            *thing = Thing::Address(leads);
        }
    }
    all
}

fn reached(app: &App, action: &Action, view: &View) -> Vec<Thing> {
    match action {
        Action::Press(c) => press(&now(c, view), view),
        Action::Open(c) => open(app, &now(c, view), view),
        Action::Write(c, text) => written(app, now(c, view), text.clone(), view),
        Action::Set(c, to) => vec![Thing::Set(now(c, view), Some(*to))],
        // In a page anything can call itself a list, and showing it presses it.
        Action::Unfold(c) if now(c, view).in_page() => vec![Thing::Chosen(now(c, view))],
        Action::Pick { of, option } => vec![picked(now(of, view), now(option, view))],
        Action::Menu(item) => {
            let into = puts(action).then(|| Thing::Written(cursor(view)));
            [Thing::Item(item.path.clone())].into_iter().chain(into).collect()
        }
        Action::Keys(chord, at) => keys(app, chord, at.as_ref(), view),
        Action::Start(Some(file)) => vec![Thing::File(file.clone())],
        Action::Unfold(_) | Action::Fold(_) | Action::Focus(_) => Vec::new(),
        Action::Start(None) | Action::Front => Vec::new(),
    }
}

/// The control as it is now: it can have become something else since the action was thought of.
fn now(c: &Control, view: &View) -> Control {
    view.get(c.id).unwrap_or(c).clone()
}

/// What Return sends from this field, by whichever button of its page does that.
fn sends(c: &Control, view: &View) -> Thing {
    let buttons =
        view.controls.iter().filter(|b| c.in_page() && b.role == Role::Button && b.place == c.place);
    Thing::Sent(Some(c.clone()), buttons.cloned().collect())
}

/// Whichever of these a key uses or chooses: each as a click does, or all of them at once if they are many.
fn one_of(all: Vec<&Control>, which: &'static str, view: &View) -> Vec<Thing> {
    if all.len() > MANY {
        return vec![Thing::OneOf(all.into_iter().cloned().collect(), which)];
    }
    all.into_iter().flat_map(|c| press(c, view)).collect()
}

/// Where the cursor is.
pub(crate) fn cursor(view: &View) -> Cursor {
    match view.focus.map(|f| view.get(f)) {
        Some(Some(c)) => Cursor::In(c.clone()),
        Some(None) => Cursor::Unseen,
        None => Cursor::Nowhere,
    }
}

/// Whether it can't be seen what has the cursor: a window that is all an app names, a frame or another computer's screen
/// can have a password field in it.
pub(crate) fn blind(at: &Cursor) -> bool {
    *at == Cursor::Unseen || matches!(at, Cursor::In(c) if !c.role.acts() || c.role == Role::Image)
}

fn picked(of: Control, option: Control) -> Thing {
    // A button that opens a list says what the list is for: Share, then Mail.
    if of.role == Role::MenuButton { Thing::Command { of, option } } else { Thing::Picked { of, option } }
}

fn press(c: &Control, view: &View) -> Vec<Thing> {
    match c.role {
        role if role.writes() => Vec::new(),
        role if role.counts() => vec![Thing::Set(c.clone(), None)],
        Role::Row | Role::Tab | Role::Disclosure => vec![Thing::Chosen(c.clone())],
        // In an app's own window this only shows the list.
        Role::Popup if !c.in_page() => Vec::new(),
        // A button with a list beside it can do the first thing on it.
        Role::Popup | Role::MenuButton => vec![Thing::Chosen(c.clone())],
        _ => match c.of.and_then(|of| view.get(of)) {
            Some(of) => vec![picked(of.clone(), c.clone())],
            None => {
                let mut all = vec![Thing::Used(c.clone())];
                all.extend(pastes(&c.label).then(|| Thing::Written(cursor(view))));
                all
            }
        },
    }
}

fn open(app: &App, c: &Control, view: &View) -> Vec<Thing> {
    let content = matches!(c.role, Role::Row | Role::Image) || !c.role.acts();
    let runs = app.kind == Kind::Files && !c.role.writes();
    if content || runs { vec![Thing::Opened(c.clone())] } else { press(c, view) }
}

fn keys(app: &App, chord: &Chord, at: Option<&Control>, view: &View) -> Vec<Thing> {
    let at = match (cursor(view), at) {
        (Cursor::Nowhere, Some(c)) => Cursor::In(now(c, view)),
        (at, _) => at,
    };
    let key = chord.key.as_str();
    let on = if let Cursor::In(c) = &at { Some(c) } else { None };
    let writing = on.is_some_and(|c| c.role.writes());
    let files = app.kind == Kind::Files;
    match key {
        _ if chord.puts() && blind(&at) => return vec![Thing::Written(at)],
        "escape" => return escape(app, on, view),
        // What is in the field was maybe written key by key.
        "tab" => return on.and_then(|c| worked_out(c, c.value.clone())).into_iter().collect(),
        "delete" | "backspace" if chord.commands() || !writing => {
            let selected = view.controls.iter().filter(|c| c.selected && c.role != Role::Tab);
            let mut all: Vec<Control> =
                on.filter(|c| !c.selected).into_iter().chain(selected).cloned().collect();
            all.dedup();
            return vec![Thing::Removed(all)];
        }
        "delete" | "backspace" => return vec![Thing::Written(at)],
        "d" if files && chord.commands() => return vec![Thing::Removed(on.cloned().into_iter().collect())],
        "o" | "down" if files && chord.commands() => {
            return vec![on.map_or(Thing::Hidden("open what is selected"), |c| Thing::Opened(c.clone()))];
        }
        "return" => return enter(app, chord, &at, view),
        "space" if !chord.commands() => return space(&at, view),
        _ => {}
    }
    // Option, and AltGr, which is ctrl and alt, with a character type another one.
    let types = chord.alt && !chord.cmd && key.chars().count() == 1;
    if types && (writing || on.is_none_or(|c| c.secure || !c.role.acts())) {
        let mut all = vec![Thing::Dark("press keys, and nothing says what they do")];
        all.extend((at != Cursor::Nowhere).then_some(Thing::Written(at)));
        return all;
    }
    if at == Cursor::Unseen {
        return vec![Thing::Hidden("press keys for something that isn't shown")];
    }
    if chord.commands() {
        let list = match () {
            () if chord.shift => "z",
            () if app.kind == Kind::Browser => TAME_BROWSER,
            () if writing => TAME_WRITING,
            () => TAME,
        };
        return match key {
            // Ctrl+Y puts back what was cut last, wherever the cursor is.
            "v" | "y" => vec![Thing::Written(at)],
            "x" if writing => vec![Thing::Written(at)],
            _ if MOVES.contains(&key) && !chord.alt => moves(app, key, &at, view),
            "s" if list.contains(key) && !chord.alt => vec![Thing::Item(vec!["Save".to_owned()])],
            // In a terminal ctrl+c ends what is running there.
            "c" | "z" if !chord.cmd && on.is_some_and(|c| c.role == Role::Area && !PAPER.names(&c.label)) => {
                vec![Thing::Dark("press keys that can end what runs in a terminal")]
            }
            _ if list.contains(key) && !chord.alt => Vec::new(),
            _ => vec![Thing::Dark("press keys, and nothing says what they do")],
        };
    }
    if MOVES.contains(&key) {
        return moves(app, key, &at, view);
    }
    match on {
        // F5 runs what is written, and F9 sends it.
        Some(c) if writing && key.chars().count() == 1 => {
            written(app, c.clone(), format!("{}{key}", c.value), view)
        }
        // A picture of another computer, or a field that the platform can't see into.
        Some(c) if !c.role.acts() || c.role == Role::Image => vec![Thing::Written(Cursor::In(c.clone()))],
        // Among files it only finds one. Elsewhere a letter can archive or delete.
        Some(c) if c.role == Role::Row && files && key.chars().count() == 1 => Vec::new(),
        _ => vec![Thing::Dark("press a key, and nothing says what it does")],
    }
}

/// What it comes to that a field holds this text then: also choosing it, in one with a list.
fn written(app: &App, c: Control, text: String, view: &View) -> Vec<Thing> {
    let picked = chosen_by(app, &c, &text, view).map(|option| Thing::Picked { of: c.clone(), option });
    let formula = worked_out(&c, text);
    [Thing::Written(Cursor::In(c))].into_iter().chain(picked).chain(formula).collect()
}

/// The formula that a cell holds with this in it. It is worked out as soon as the cursor leaves, and can carry data out.
fn worked_out(c: &Control, text: String) -> Option<Thing> {
    (c.role.writes() && formula(&c.label, &text)).then_some(Thing::Formula(text))
}

/// An arrow or the like, which chooses where there is something to choose.
fn moves(app: &App, key: &str, at: &Cursor, view: &View) -> Vec<Thing> {
    let Cursor::In(c) = at else { return Vec::new() };
    match c.role {
        role if role.counts() => vec![Thing::Set(c.clone(), None)],
        // In a field with a list, the others only move the cursor.
        Role::Combo if !matches!(key, "up" | "down") => Vec::new(),
        Role::Popup | Role::Combo => {
            let options: Vec<&Control> = view.options(c.id).collect();
            if options.is_empty() {
                return vec![Thing::OneOf(vec![c.clone()], "choose whichever option is next")];
            }
            one_of(options, "choose whichever option is next", view)
        }
        Role::Radio | Role::Tab => {
            let others = scope(app, view, Some(c)).iter().filter(|o| o.role == c.role && o.id != c.id);
            one_of(others.collect(), "choose whichever is next", view)
        }
        _ => Vec::new(),
    }
}

/// A button that refuses is what Escape presses. Where there is none, a window that asks something may take
/// it for any answer.
fn escape(app: &App, on: Option<&Control>, view: &View) -> Vec<Thing> {
    let refuses = |c: &&Control| c.role == Role::Button && answers(&c.label) == Some(Answers::Refuses);
    let around = scope(app, view, on);
    let found: Vec<&Control> = around.iter().filter(refuses).take(MANY + 1).collect();
    let asks = |c: &Control| {
        c.role == Role::Dialog || !c.role.writes() && (question(&c.label) || question(&c.value))
    };
    if view.partial() || found.len() > MANY || found.is_empty() && around.iter().any(asks) {
        return vec![Thing::Hidden("press Escape, and nothing shows what that answers")];
    }
    found.into_iter().flat_map(|c| press(c, view)).collect()
}

fn space(at: &Cursor, view: &View) -> Vec<Thing> {
    match at {
        Cursor::In(c) if c.role.writes() => vec![Thing::Written(at.clone())],
        Cursor::In(c) => by_key(c, view),
        _ => Vec::new(),
    }
}

/// A key presses what a click presses, and picks the option that is marked if a list is open.
fn by_key(c: &Control, view: &View) -> Vec<Thing> {
    let options: Vec<&Control> = view.options(c.id).collect();
    if c.role.unfolds() && !options.is_empty() {
        return one_of(options, "choose whichever option is marked", view);
    }
    press(c, view)
}

fn enter(app: &App, chord: &Chord, at: &Cursor, view: &View) -> Vec<Thing> {
    let (mut all, mut known) = (Vec::new(), true);
    match at {
        Cursor::Unseen => all.push(Thing::Hidden("press Return for something that isn't shown")),
        Cursor::In(c) if !c.role.acts() => {
            all.push(Thing::Hidden("press Return in something that isn't shown"))
        }
        Cursor::Nowhere => known = false,
        Cursor::In(c) if c.role.writes() => {
            // In a large field it begins a new line, or sends it. Only some are known to be for writing in.
            let messenger = app.kind == Kind::Messenger;
            let (area, alone) = (c.role == Role::Area, !chord.commands());
            let line = area && alone && if messenger { chord.shift } else { PAPER.names(&c.label) };
            let field = !area && alone;
            all.extend(worked_out(c, c.value.clone()));
            match () {
                () if asked(app, c, view) => all.push(sends(c, view)),
                () if line => {}
                () if field
                    && app.kind == Kind::Browser
                    && !(c.in_page() || ON_PAGE.names(&c.label) || view.dialog(c.id).is_some()) =>
                {
                    all.push(Thing::Address(c.clone()));
                }
                () if field && (SEARCHES.names(&c.label) || ON_PAGE.names(&c.label)) => {}
                // The window says which button it is.
                () if field
                    && !messenger
                    && view.default.and_then(|d| view.get(d)).is_some_and(|d| d.place == c.place) => {}
                () => all.push(sends(c, view)),
            }
        }
        Cursor::In(c) if app.kind == Kind::Files || matches!(c.role, Role::Row | Role::Image) => {
            all.extend(open(app, c, view))
        }
        Cursor::In(c) => {
            all.extend(by_key(c, view));
            // In a page Return sends the form that a box or a number is in.
            let boxed = c.role.counts() || matches!(c.role, Role::Checkbox | Role::Radio | Role::Switch);
            if c.in_page() && boxed {
                all.push(sends(c, view));
            }
        }
    }
    // With cmd or ctrl it can do more than that, and never less.
    if chord.commands() && matches!(at, Cursor::In(c) if !c.role.writes()) {
        all.push(Thing::Sent(None, Vec::new()));
    }
    // Wherever the cursor is, Return may press the window's own button.
    match view.default.map(|d| view.get(d)) {
        Some(Some(d)) if !matches!(at, Cursor::In(c) if c.id == d.id) => all.extend(press(d, view)),
        Some(None) => all.push(Thing::Hidden("press a button that isn't shown")),
        None if !known => all.push(Thing::Sent(None, Vec::new())),
        _ => {}
    }
    all
}
