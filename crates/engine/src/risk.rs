//! Whether a step is one for the person to decide, going by what will really happen.
//!
//! Names can hide what they mean. So whatever can't be read, such as a button without a name or one
//! word in two alphabets, counts as risky too.

use std::fmt;

use crate::chord::Chord;
use crate::hands::{Action, App, Kind, MenuItem};
use crate::letters::{readable, spaced};
use crate::meaning::{
    Agrees, agrees, at_once, context, declined, name, on_page, pasting, places, searches, warns,
};
use crate::text::plainly;
use crate::view::{Control, Role, View};

/// Why a person should decide.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Risk {
    /// It goes to other people.
    Send,
    /// Something is lost.
    Delete,
    /// It costs money.
    Pay,
    /// Others can see it or get it.
    Publish,
    /// It puts a program on the computer, or lets one run.
    Install,
    /// It opens a file, which can run it.
    Open,
    /// It goes to an address, which can carry data out.
    Go,
    /// What it does can't be seen.
    Unclear,
    /// The agent says so.
    Marked,
}

impl fmt::Display for Risk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Risk::Send => "sends something",
            Risk::Delete => "deletes something",
            Risk::Pay => "costs money",
            Risk::Publish => "makes something public",
            Risk::Install => "installs or runs something",
            Risk::Open => "opens a file",
            Risk::Go => "goes to an address",
            Risk::Unclear => "can't be told from its name",
            Risk::Marked => "is risky, the agent says",
        })
    }
}

/// Signs that stand on ordinary buttons, such as a calculator's.
const SIGNS: &str = "+-−–×÷*/=%.,:;<>()[]{}√π∞±^&|~#$€£¥°'\"!?@_\\→←↑↓↔‹›«»▲▼◀▶△▽◁▷⏎⌫⏪⏩⏸⏯⏹⋯…•☰≡⌘⇧⌥✓✔";
/// How many controls a window has at most when it only asks something.
pub(crate) const SMALL: usize = 40;
/// Keys with a modifier that do no harm when no menu says what they stand for.
const TAME: [&str; 32] = [
    "s", "c", "v", "x", "a", "z", "y", "f", "g", "n", "t", "b", "i", "u", "l", "+", "-", "=", "0", "1", "2",
    "3", "left", "right", "up", "down", "home", "end", "pageup", "pagedown", "tab", "escape",
];
/// Keys that move a slider.
const MOVES: [&str; 8] = ["left", "right", "up", "down", "home", "end", "pageup", "pagedown"];
/// In an app that runs what it opens.
const OPENS: [&str; 16] = [
    "open",
    "run",
    "extract",
    "launch",
    "öffnen",
    "ausführen",
    "ouvrir",
    "exécuter",
    "abrir",
    "ejecutar",
    "executar",
    "apri",
    "esegui",
    "openen",
    "открыть",
    "выполнить",
];

/// Why a person should decide on something.
pub(crate) struct Found {
    /// Every risk in it. A job has to cover them all.
    pub(crate) risks: Vec<Risk>,
    /// What it is, for the person to read.
    pub(crate) what: String,
    /// The same, uncut, to tell whether it still is the same.
    pub(crate) exactly: String,
}

impl Found {
    fn new(risk: Risk, what: impl Into<String>) -> Found {
        let what = what.into();
        Found { risks: vec![risk], exactly: what.clone(), what }
    }

    /// A name that says it itself.
    fn named(label: &str) -> Option<Found> {
        let risks = name(label);
        (!risks.is_empty()).then(|| Found { risks, what: quoted(label), exactly: label.to_owned() })
    }

    /// The risk to name first: one that can be told, if there is one.
    pub(crate) fn risk(&self) -> Risk {
        *self.risks.iter().find(|r| **r != Risk::Unclear).unwrap_or(&Risk::Unclear)
    }
}

/// Why a person should decide on this. Nothing if it is ordinary.
pub(crate) fn of(app: &App, action: &Action, view: &View, marked: bool) -> Option<Found> {
    let found = match action {
        Action::Press(c) => press(app, c, view),
        Action::Open(c) if app.kind == Kind::Files || names_a_file(&c.label) => {
            Some(Found::new(Risk::Open, quoted(&c.label)))
        }
        // On anything else than a file it comes to a press.
        Action::Open(c) => press(app, c, view),
        Action::Pick { option, .. } if unnamed(option) => {
            Some(Found::new(Risk::Unclear, "an option with no name"))
        }
        // A button that opens a list says what the list is for: Share, then Mail.
        Action::Pick { of, option } => Found::named(&option.label)
            .or_else(|| (of.role == Role::MenuButton).then(|| Found::named(&of.label))?)
            .or_else(|| says(view.around(of.id), &option.label, at_once)),
        Action::Set(c, _) => Found::named(&c.label),
        // In a page, any button can call itself a list, and showing it presses it.
        Action::Unfold(c) if c.page => used(app, c, view),
        Action::Menu(item) => menu(app, &item.path),
        Action::Keys(chord, at) => keys(app, chord, at.as_ref(), view),
        Action::Start(Some(file)) => Some(Found::new(Risk::Open, quoted(file))),
        Action::Start(None) | Action::Front | Action::Focus(_) | Action::Write(..) => None,
        Action::Unfold(_) | Action::Fold(_) => None,
    };
    match found {
        // A job covers what the person read, and that the agent has doubts wasn't part of it.
        Some(mut found) if marked => {
            found.risks.push(Risk::Marked);
            Some(found)
        }
        found => found.or_else(|| marked.then(|| Found::new(Risk::Marked, called(action)))),
    }
}

fn quoted(s: &str) -> String {
    format!("“{}”", plainly(s))
}

fn called(action: &Action) -> String {
    match action {
        Action::Menu(item) => quoted(&item.path.join(" > ")),
        Action::Keys(chord, _) => chord.to_string(),
        Action::Pick { option, .. } => quoted(&option.label),
        a => a.control().map_or(String::new(), title),
    }
}

/// What to call a control when asking about it.
fn title(c: &Control) -> String {
    if unnamed(c) { format!("{} with no name", c.role.word()) } else { quoted(&c.label) }
}

fn button(c: &Control) -> bool {
    matches!(
        c.role,
        Role::Button | Role::Link | Role::MenuItem | Role::Option | Role::MenuButton | Role::Image
    )
}

fn unnamed(c: &Control) -> bool {
    readable(&c.label).trim().is_empty()
}

/// Whether a word in it looks like a file's name: "invoice.pdf.exe · 2 MB".
fn names_a_file(label: &str) -> bool {
    readable(label).split(' ').any(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        word.rsplit_once('.').is_some_and(|(name, kind)| {
            !name.is_empty() && kind.len() <= 5 && kind.starts_with(|c: char| c.is_ascii_alphabetic())
        })
    })
}

fn press(app: &App, c: &Control, view: &View) -> Option<Found> {
    match c.role {
        // Choosing one of these shows something. What is in a row was written by anyone.
        Role::Row | Role::Tab | Role::Disclosure | Role::Field | Role::Area | Role::Combo => None,
        _ => used(app, c, view),
    }
}

/// Whatever a control calls itself: it is pressed, and what stands on it and around it says what for.
fn used(app: &App, c: &Control, view: &View) -> Option<Found> {
    let around = view.around(c.id);
    let small = around.len() <= SMALL;
    if let Some(mut found) = Found::named(&c.label) {
        // What a small window says is about this, so the person should read it.
        if let Some(more) = says(around, &c.label, context).filter(|_| small) {
            found.what = more.what;
        }
        return Some(found);
    }
    if app.kind == Kind::Files && button(c) && opens(&c.label) {
        return Some(Found::new(Risk::Open, quoted(&c.label)));
    }
    if matches!(c.role, Role::Checkbox | Role::Switch | Role::Radio | Role::Slider | Role::Stepper) {
        return None;
    }
    if unnamed(c) {
        return Some(Found::new(Risk::Unclear, title(c)));
    }
    let found = match agrees(&c.label) {
        Agrees::ToNothing => None,
        Agrees::Declines => says(around, &c.label, declined),
        Agrees::ToWhatItSays => says(around, &c.label, context),
        Agrees::ToSomething => {
            says(around, &c.label, context).or_else(|| Some(Found::new(Risk::Unclear, quoted(&c.label))))
        }
        // A small window is about one thing. In a large one, a warning is about something else.
        Agrees::Perhaps => small.then(|| says(around, &c.label, warns)).flatten(),
    };
    let says = readable(&c.label);
    let sign = |s: char| SIGNS.contains(s) || s.is_whitespace();
    let unknown = !says.chars().any(char::is_alphanumeric) && !says.chars().all(sign);
    found.or_else(|| unknown.then(|| Found::new(Risk::Unclear, quoted(&c.label))))
}

/// What the window says of a button that agrees to it: the plainest of it, and how much more there is.
fn says(around: &[Control], label: &str, means: fn(&str) -> Vec<Risk>) -> Option<Found> {
    let told = around.iter().filter(|t| t.speaks() || t.role == Role::Window);
    let told = told.flat_map(|t| [&t.label, &t.value]).map(|t| (means(t), t));
    let told: Vec<(Vec<Risk>, &String)> = told.filter(|(risks, _)| !risks.is_empty()).collect();
    let plain = |risks: &Vec<Risk>| risks.iter().any(|r| *r != Risk::Unclear);
    let (_, first) = told.iter().find(|(risks, _)| plain(risks)).or(told.first())?;
    let mut what = format!("{}, where the window says {}", quoted(label), quoted(first));
    if told.len() > 1 {
        what += &format!(" and {} more to read", told.len() - 1);
    }
    let any_plain = told.iter().any(|(risks, _)| plain(risks));
    let mut risks: Vec<Risk> = told.iter().flat_map(|(r, _)| r).copied().collect();
    risks.retain(|r| !any_plain || *r != Risk::Unclear);
    let exactly = told.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n");
    Some(Found { risks, what, exactly })
}

fn menu(app: &App, path: &[String]) -> Option<Found> {
    let whole = path.join(" > ");
    // The menu's own name says where it is, not what it does. A menu inside it does: Share > Mail.
    let telling = if path.len() > 1 { &path[1..] } else { path };
    let inner = &telling[..telling.len().saturating_sub(1)];
    let looking = inner.last().is_some_and(|p| places(p));
    let mut risks: Vec<Risk> = telling.iter().rev().flat_map(|p| name(p)).filter(|_| !looking).collect();
    if risks.is_empty() && app.kind == Kind::Files && telling.iter().any(|p| opens(p)) {
        risks.push(Risk::Open);
    }
    (!risks.is_empty()).then(|| Found { risks, what: quoted(&whole), exactly: whole })
}

/// Whether a menu item types something where the cursor is.
pub(crate) fn pastes(item: &MenuItem) -> bool {
    item.path.last().is_some_and(|last| pasting(last))
}

fn opens(label: &str) -> bool {
    spaced(&readable(label)).split(' ').any(|w| OPENS.contains(&w))
}

/// Keys no menu item stands for.
fn keys(app: &App, chord: &Chord, at: Option<&Control>, view: &View) -> Option<Found> {
    let because = |risk, what: &str| Some(Found::new(risk, format!("{what} ({chord})")));
    let writing = at.is_some_and(|c| c.role.writes());
    let is = |roles: &[Role]| at.is_some_and(|c| roles.contains(&c.role));
    let files = app.kind == Kind::Files;
    if at.is_none() && view.focus.is_some() && !chord.is("escape") {
        return because(Risk::Unclear, "keys for something that isn't shown");
    }
    match chord.key.as_str() {
        // In a text field it removes a character; in a list, whatever is selected.
        "delete" | "backspace" if !writing || chord.cmd => return because(Risk::Delete, "delete"),
        "delete" | "backspace" => return None,
        "return" | "o" | "down" if files && (chord.is("return") || chord.commands()) => {
            return because(Risk::Open, "open what is selected");
        }
        "d" if files && chord.commands() => return because(Risk::Delete, "delete"),
        "return" => {}
        "space" if !chord.commands() => {}
        "s" if chord.alt => return because(Risk::Send, "send"),
        key if chord.commands() => {
            let tame = TAME.contains(&key) && !chord.alt;
            return if tame { None } else { because(Risk::Unclear, "keys that no menu explains") };
        }
        // These change it at once, and what to is nowhere to be read. `choose` says it.
        _ if is(&[Role::Popup, Role::Radio]) && !chord.is("tab") && !chord.is("escape") => {
            return because(Risk::Unclear, "changes a choice, unseen");
        }
        key if at.is_some_and(|c| c.role.counts()) && MOVES.contains(&key) => {
            return at.and_then(|c| Found::named(&c.label));
        }
        // One key can be a command: # deletes in some mail pages. In a list it only finds a row.
        key if key.chars().count() == 1 || key.starts_with('f') => {
            let harmless = writing || at.is_some_and(|c| c.role == Role::Row && !c.page);
            return if harmless { None } else { because(Risk::Unclear, "a key that nothing explains") };
        }
        _ => return None,
    }
    enter(app, chord, at, view)
}

/// Return, and Space on something that isn't text.
fn enter(app: &App, chord: &Chord, at: Option<&Control>, view: &View) -> Option<Found> {
    if let Some(on) = at.filter(|c| !c.role.writes()) {
        match on.role {
            Role::Popup | Role::MenuButton if view.options(on.id).next().is_some() => {
                let what = format!("whichever option of {} is marked ({chord})", quoted(&on.label));
                return Some(Found::new(Risk::Unclear, what));
            }
            // In a page, any button can call itself this.
            Role::Popup | Role::MenuButton if on.page => return used(app, on, view),
            Role::Popup => return None,
            Role::Row | Role::Tab | Role::Disclosure => {}
            _ => return press(app, on, view),
        }
    }
    if chord.is("space") {
        return None;
    }
    let field = at.filter(|c| c.role.writes());
    if chord.shift && !chord.commands() && field.is_some_and(|c| c.role == Role::Area) {
        return None;
    }
    let plain = !chord.commands();
    let address = app.kind == Kind::Browser && field.is_some_and(|c| !c.page && !on_page(&c.label));
    let default = || view.default.and_then(|b| view.get(b)).and_then(|b| press(app, b, view));
    if plain && !address && field.is_some_and(|c| c.role != Role::Area && searches(&c.label)) {
        return default();
    }
    let off = |risk, does: &str| {
        let from = field.map(|c| format!(" what is in {}: {}", quoted(&c.label), quoted(&c.value)));
        let exactly = field.map_or(String::new(), |c| c.value.clone());
        Some(Found {
            risks: vec![risk],
            what: format!("{does}{} ({chord})", from.unwrap_or_default()),
            exactly,
        })
    };
    if app.kind == Kind::Messenger || !plain {
        return off(Risk::Send, "send");
    }
    if let Some(found) = default() {
        return Some(found);
    }
    match field {
        Some(c) if address => {
            let what = format!("go to {}, by {}", host(&c.value), quoted(&c.value));
            Some(Found { risks: vec![Risk::Go], what, exactly: c.value.clone() })
        }
        Some(c) if c.page => off(Risk::Send, "send"),
        _ => None,
    }
}

/// Where an address leads, whatever else it says: `https://bank.example.com:x@evil.example.com/` leads to
/// evil.example.com, and so does `evil.example.com/?https://bank.example.com`.
fn host(address: &str) -> String {
    let clear = readable(address);
    let clear = clear.trim();
    let scheme = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    let rest = match clear.split_once(':') {
        // Browsers don't care how many slashes there are, or which.
        Some((s, rest)) if ["http", "https"].iter().any(|web| s.eq_ignore_ascii_case(web)) => {
            rest.trim_start_matches(['/', '\\'])
        }
        Some((s, rest)) if scheme(s) => rest.strip_prefix("//").unwrap_or(clear),
        _ => clear,
    };
    let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest);
    plainly(host.rsplit('@').next().unwrap_or(host).trim())
}
