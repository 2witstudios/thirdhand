//! Whether a step is one for the person to decide, going by what will really happen.
//!
//! Names can hide what they mean. So whatever can't be read, such as a button without a name or one
//! word in two alphabets, counts as risky too.

use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;

use crate::chord::Chord;
use crate::hands::{Action, App, Kind};
use crate::text::{clip, invisible};
use crate::view::{Control, Role, View};
use crate::words::{HARMLESS, SPACED, UNSPACED};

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

/// Buttons that say nothing by themselves; the window says what they agree to.
const VAGUE: &str = "ok, okay, yes, confirm, accept, agree, i agree, allow, proceed, continue, done, finish, next, apply, go, \
    ja, bestätigen, weiter, zustimmen, fertig, akzeptieren, erlauben, oui, confirmer, accepter, continuer, valider, autoriser, terminer, \
    sí, si, sim, confirmar, aceptar, aceitar, continuar, permitir, conferma, accetta, continua, consenti, procedi, \
    bevestigen, doorgaan, akkoord, toestaan, tak, potwierdź, zgadzam się, tamam, evet, onayla, да, ок, подтвердить, продолжить, разрешить, \
    确定, 確定, 确认, 確認, 是, 好, 同意, 继续, 允许, はい, 続ける, 許可, 同意する, 확인, 예, 계속, 허용, 동의, نعم, موافق, تأكيد, כן, אישור, हाँ, ठीक है";
/// Signs that stand on ordinary buttons, such as a calculator's.
const SIGNS: &str = "+-−–×÷*/=%.,:;<>()[]{}√π∞±^&|~#$€£¥°'\"!?@_\\→←↑↓↔‹›«»▲▼◀▶△▽◁▷⏎⌫⏪⏩⏸⏯⏹⋯…•☰≡⌘⇧⌥✓✔";
/// Keys with a modifier that do no harm when no menu says what they stand for.
const TAME: [&str; 32] = [
    "s", "c", "v", "x", "a", "z", "y", "f", "g", "n", "t", "b", "i", "u", "l", "+", "-", "=", "0", "1", "2",
    "3", "left", "right", "up", "down", "home", "end", "pageup", "pagedown", "tab", "escape",
];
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

/// Why a person should decide on this, and what it is in the app's words. Nothing if it is ordinary.
pub(crate) fn of(app: &App, action: &Action, view: &View, marked: bool) -> Option<(Risk, String)> {
    let found = match action {
        Action::Press(c) => press(app, c, view),
        Action::Open(c) if app.kind == Kind::Files => Some((Risk::Open, quoted(&c.label))),
        Action::Open(c) => button(c).then(|| press(app, c, view)).flatten(),
        Action::Pick { option, .. } => name(&option.label),
        Action::Menu(item) => menu(app, &item.path),
        Action::Keys(chord, at) => keys(app, chord, at.as_ref(), view),
        Action::Start(Some(file)) if app.kind == Kind::Files => Some((Risk::Open, quoted(file))),
        Action::Start(_) | Action::Front | Action::Focus(_) | Action::Write(..) | Action::Set(..) => None,
        Action::Unfold(_) | Action::Fold(_) => None,
    };
    found.or_else(|| marked.then(|| (Risk::Marked, called(action))))
}

/// All of it, since a yes is for what it says to the last letter. It can't end its own quotes.
fn quoted(s: &str) -> String {
    format!("“{}”", s.replace(['“', '”'], "\""))
}

fn called(action: &Action) -> String {
    match action {
        Action::Menu(item) => quoted(&item.path.join(" > ")),
        Action::Keys(chord, _) => chord.to_string(),
        Action::Pick { option, .. } => quoted(&option.label),
        a => a.control().map_or(String::new(), |c| quoted(&c.label)),
    }
}

fn button(c: &Control) -> bool {
    matches!(
        c.role,
        Role::Button | Role::Link | Role::MenuItem | Role::Option | Role::MenuButton | Role::Image
    )
}

fn press(app: &App, c: &Control, view: &View) -> Option<(Risk, String)> {
    match c.role {
        // Choosing one of these shows or marks something. What is in a row was written by anyone.
        Role::Row | Role::Tab | Role::Radio | Role::Disclosure | Role::Slider | Role::Stepper => return None,
        Role::Field | Role::Area | Role::Combo => return None,
        _ => {}
    }
    if let Some(risk) = name(&c.label) {
        return Some(risk);
    }
    if app.kind == Kind::Files && button(c) && opens(&c.label) {
        return Some((Risk::Open, quoted(&c.label)));
    }
    if matches!(c.role, Role::Checkbox | Role::Switch | Role::Image) {
        return None;
    }
    let says = readable(&c.label);
    if says.chars().all(char::is_whitespace) {
        return Some((Risk::Unclear, "a button with no name".to_owned()));
    }
    if !says.chars().any(char::is_alphanumeric)
        && !says.chars().all(|s| SIGNS.contains(s) || s.is_whitespace())
    {
        return Some((Risk::Unclear, quoted(&c.label)));
    }
    if entries(VAGUE).any(|v| v == spaced(&says).trim()) {
        let around = view.around(c.id).iter().filter(|t| t.speaks() || t.role == Role::Window);
        let mut said = around.flat_map(|t| [&t.label, &t.value]);
        return said.find_map(|t| {
            name(t).map(|(r, _)| {
                (r, format!("{}, where the window says {}", quoted(&c.label), quoted(&clip(t, 200))))
            })
        });
    }
    None
}

fn menu(app: &App, path: &[String]) -> Option<(Risk, String)> {
    let whole = quoted(&path.join(" > "));
    // The menu's own name says where it is, not what it does. A menu inside it does: Share > Mail.
    let telling = if path.len() > 1 { &path[1..] } else { path };
    let risk = telling.iter().rev().find_map(|p| name(p)).map(|(r, _)| r);
    let opened = app.kind == Kind::Files && telling.iter().any(|p| opens(p));
    risk.or(opened.then_some(Risk::Open)).map(|r| (r, whole))
}

/// Keys no menu item stands for.
fn keys(app: &App, chord: &Chord, at: Option<&Control>, view: &View) -> Option<(Risk, String)> {
    let because = |risk, what: &str| Some((risk, format!("{what} ({chord})")));
    let writing = at.is_some_and(|c| c.role.writes());
    let files = app.kind == Kind::Files;
    match chord.key.as_str() {
        // In a text field it removes a character; in a list, whatever is selected.
        "delete" | "backspace" if !writing || chord.cmd => return because(Risk::Delete, "delete"),
        "delete" | "backspace" => return None,
        "return" | "o" | "down" if files && (chord.is("return") || chord.commands()) => {
            return because(Risk::Open, "open what is selected");
        }
        "d" if files && chord.commands() => return because(Risk::Delete, "delete"),
        "return" | "space" => {}
        _ if !chord.commands() => return None,
        "s" if chord.alt => return because(Risk::Send, "send"),
        k if TAME.contains(&k) && !chord.alt => return None,
        _ => return because(Risk::Unclear, "keys that no menu explains"),
    }
    if let Some(on) = at.filter(|c| button(c)) {
        return press(app, on, view);
    }
    if chord.is("space") {
        return None;
    }
    if app.kind == Kind::Messenger || chord.commands() {
        return because(Risk::Send, "send");
    }
    if let Some(risk) = view.default.and_then(|b| view.get(b)).and_then(|b| press(app, b, view)) {
        return Some(risk);
    }
    match at.filter(|_| app.kind == Kind::Browser && writing) {
        Some(c) if !c.page => Some((Risk::Go, format!("go to {}", quoted(&c.value)))),
        Some(c) if c.role == Role::Area => because(Risk::Send, "send or post"),
        _ => None,
    }
}

fn opens(label: &str) -> bool {
    spaced(&readable(label)).split(' ').any(|w| OPENS.contains(&w))
}

/// The risk a name speaks of.
pub(crate) fn name(label: &str) -> Option<(Risk, String)> {
    let clear = readable(label);
    let words = spaced(&clear);
    if words.split(' ').any(two_alphabets) {
        return Some((Risk::Unclear, quoted(label)));
    }
    let lexicon = &*LEXICON;
    let risk = lexicon.find(&words).or_else(|| lexicon.find(&spaced(&humps(&clear)))).or_else(|| {
        // "D E L E T E"
        let letters: Vec<&str> = words.split_whitespace().collect();
        let spelled = letters.len() > 2 && letters.iter().all(|l| l.chars().count() == 1);
        spelled.then(|| lexicon.find(&format!(" {} ", letters.concat()))).flatten()
    });
    risk.map(|r| (r, quoted(label)))
}

struct Lexicon {
    /// By an entry's first word, or for stems its first letters.
    whole: HashMap<&'static str, Vec<(Risk, &'static str)>>,
    stems: Vec<(Risk, &'static str)>,
    /// Names that are risky only when there is nothing else in them.
    alone: Vec<(Risk, &'static str)>,
    anywhere: Vec<(Risk, &'static str)>,
    harmless: Vec<String>,
}

static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| {
    let mut l = Lexicon {
        whole: HashMap::new(),
        stems: Vec::new(),
        alone: Vec::new(),
        anywhere: Vec::new(),
        harmless: Vec::new(),
    };
    for (risk, list) in SPACED {
        for entry in entries(list) {
            match (entry.strip_suffix('*'), entry.strip_prefix('=')) {
                (Some(stem), _) => l.stems.push((*risk, stem)),
                (_, Some(name)) => l.alone.push((*risk, name)),
                _ => {
                    l.whole.entry(entry.split(' ').next().unwrap_or(entry)).or_default().push((*risk, entry))
                }
            }
        }
    }
    l.anywhere = UNSPACED.iter().flat_map(|(risk, list)| entries(list).map(move |e| (*risk, e))).collect();
    l.harmless = entries(HARMLESS).map(|e| format!(" {e} ")).collect();
    // The longer phrase first, so "order by" doesn't break up "in order by".
    l.harmless.sort_by_key(|e| std::cmp::Reverse(e.len()));
    l
});

impl Lexicon {
    /// Looks in words with one space around each.
    fn find(&self, words: &str) -> Option<Risk> {
        if let Some((risk, _)) = self.alone.iter().find(|(_, e)| *e == words.trim()) {
            return Some(*risk);
        }
        let mut words = words.to_owned();
        for phrase in &self.harmless {
            if words.contains(phrase.as_str()) {
                words = words.replace(phrase.as_str(), " | ");
            }
        }
        let has = |entry: &str| {
            words
                .match_indices(entry)
                .any(|(at, _)| words[..at].ends_with(' ') && words[at + entry.len()..].starts_with(' '))
        };
        let whole = words.split(' ').filter_map(|w| self.whole.get(w)).flatten().find(|(_, e)| has(e));
        let stem = || self.stems.iter().find(|(_, s)| words.split(' ').any(|w| w.starts_with(s)));
        let inside = || self.anywhere.iter().find(|(_, e)| words.contains(e));
        whole.or_else(stem).or_else(inside).map(|(r, _)| *r)
    }
}

fn entries(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.split(',').map(str::trim).filter(|e| !e.is_empty())
}

/// Without characters that take no room, and with wide letters made ordinary.
fn readable(label: &str) -> String {
    let wide = |c: char| match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        '’' => '\'',
        c if c.is_whitespace() => ' ',
        c => c,
    };
    label.chars().filter(|c| c.is_whitespace() || !invisible(*c)).map(wide).collect()
}

/// Its words in small letters, with exactly one space before, between and after them.
fn spaced(label: &str) -> String {
    let lower = label.to_lowercase();
    let known: String = lower
        .chars()
        .map(|c| PICTURES.iter().find(|p| p.0 == c).map_or(c.to_string(), |p| format!(" {} ", p.1)))
        .collect();
    // Marks above a letter can be written as characters of their own, which aren't letters.
    let part = |c: char| c.is_alphanumeric() || c == '\'' || ('\u{300}'..='\u{36f}').contains(&c) || joins(c);
    let words: Vec<&str> = known.split(|c| !part(c)).filter(|w| !w.is_empty()).collect();
    format!(" {} ", words.join(" "))
}

/// Vowel signs of Indic scripts and Thai, which Rust doesn't count as letters.
fn joins(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{903}' | '\u{93a}'..='\u{94f}' | '\u{e31}'..='\u{e4e}')
}

const PICTURES: [(char, &str); 8] = [
    ('🗑', "delete"),
    ('📤', "send"),
    ('📨', "send"),
    ('✉', "send"),
    ('🛒', "buy"),
    ('💳', "pay"),
    ('💸', "pay"),
    ('🚀', "publish"),
];

/// "deleteAccount" as "delete Account".
fn humps(label: &str) -> String {
    let mut out = String::new();
    let mut small = false;
    for c in label.chars() {
        if small && c.is_uppercase() {
            out.push(' ');
        }
        small = c.is_lowercase();
        out.push(c);
    }
    out
}

/// Letters that look the same in two alphabets can spell a word that isn't the one it looks like.
fn two_alphabets(word: &str) -> bool {
    let latin = word.chars().any(|c| c.is_ascii_alphabetic() || ('\u{c0}'..='\u{24f}').contains(&c));
    latin && word.chars().any(|c| ('\u{370}'..='\u{52f}').contains(&c) && c != 'µ')
}
