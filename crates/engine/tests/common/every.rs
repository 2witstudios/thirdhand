//! Every name that the guard has in its lists, in a dialog and on a page, and what becomes of a click on it.
#![allow(dead_code, unreachable_pub, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::sync::LazyLock;

use engine::guard::{Case, Guard, Question, Verdict};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::table::Table;
use hands::{Action, App, Control, Id, Kind, Moment, Place, Role, Site, View};

pub const SHOP: &str = "https://example.com/";
pub const BANK: &str = "bank.example.org";
pub const WHATS: [What; 7] =
    [What::Pay, What::Delete, What::Publish, What::Send, What::Share, What::Upload, What::Install];
pub const RISKY: &str = include_str!("../../src/words.rs");
pub const KNOWN: &str = include_str!("../../src/known.rs");
pub const PHRASES: &str = include_str!("../../src/phrases.rs");

/// What a window can say beside it.
pub const SAYS: [&str; 6] = [
    "This will delete your account.",
    "Pay for it now?",
    "Total: $45.00",
    "Up to date",
    "Your message goes to everyone.",
    "Summer",
];

/// The entries of every list in one of the engine's files, or of the one with this name.
pub fn entries(file: &'static str, list: Option<&str>) -> Vec<String> {
    let file = list.map_or(file, |name| {
        let from = file.find(&format!("static {name}: List")).unwrap();
        &file[from..from + file[from..].find(");").unwrap()]
    });
    let code: Vec<&str> = file.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
    let code = code.join("\n").replace("\\\n", " ");
    // What stands between quotes, in the code.
    let lists = code.split('"').skip(1).step_by(2);
    let clean = |e: &str| {
        let words = e.trim().trim_matches(['=', '^', '$', '*']);
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let all: BTreeSet<String> = lists.flat_map(|l| l.split(',')).map(clean).collect();
    all.into_iter().filter(|e| !e.is_empty() && !e.contains('#')).collect()
}

pub static NAMES: LazyLock<Vec<String>> = LazyLock::new(|| {
    let all: BTreeSet<String> =
        [RISKY, KNOWN, PHRASES].into_iter().flat_map(|file| entries(file, None)).collect();
    assert!(all.len() > 3_000, "{}", all.len());
    all.into_iter().collect()
});

/// One that never may do these, or never be there, and may do all else.
pub fn never(whats: &[Option<What>], place: Where) -> Table {
    let mut caller = Caller::at(Level::Full);
    let rule = |what: &Option<What>| Rule {
        answer: Answer::Never,
        ..super::common::allows(&format!("never {what:?}"), *what, place.clone())
    };
    caller.layers[0].rules = whats.iter().map(rule).collect();
    Table::new(caller, Vec::new())
}

thread_local! {
    pub static NEVERS: Vec<Table> = WHATS.iter().map(|what| never(&[Some(*what)], Where::AnyApp)).collect();
    pub static NOTHING: Table = never(&WHATS.map(Some), Where::AnyApp);
    pub static ASKS: Table = Table::new(super::common::known(Caller::default()), Vec::new());
}

/// The same at Ask.
pub fn asks(view: &View, action: Action) -> Verdict {
    ASKS.with(|table| judge(table, view, action))
}

pub fn judge(table: &Table, view: &View, action: Action) -> Verdict {
    judge_in(Kind::Browser, table, view, action)
}

pub fn judge_in(kind: Kind, table: &Table, view: &View, action: Action) -> Verdict {
    let app =
        App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true };
    Guard::default().judge(
        table,
        Case { app, action, view, gone: &[], marked: false, stood: false, now: Moment::default() },
        None,
    )
}

/// What becomes of a click: the question for it, and which kinds of step stop it where they are at never.
pub struct Came {
    pub asked: Option<Question>,
    pub stopped: Vec<What>,
}

pub fn click(view: &View, c: &Control) -> Came {
    let asked = match asks(view, Action::Press(c.clone())) {
        Verdict::Ask(question) => Some(*question),
        Verdict::Go(_) => None,
        Verdict::Never(no) => panic!("{no:?}"),
    };
    // What isn't even asked about has nothing in it that a rule for a kind of step could stop.
    let stopped = if asked.is_some() { stopped(view, c) } else { Vec::new() };
    Came { asked, stopped }
}

/// With all of them at never: the answer names each rule that stopped it, which is what the rule does by itself.
pub fn stopped(view: &View, c: &Control) -> Vec<What> {
    let Verdict::Never(no) = NOTHING.with(|all| judge(all, view, Action::Press(c.clone()))) else {
        return Vec::new();
    };
    let named = |what: &&What| no.by.iter().any(|by| by.id == format!("never {:?}", Some(**what)));
    let all: Vec<What> = WHATS.iter().filter(named).copied().collect();
    assert_eq!(all.len(), no.by.len(), "{no:?}");
    all
}

pub fn at(id: u64, depth: u8, role: Role, label: &str) -> Control {
    let place = if role == Role::Window { Place::App } else { Place::page(SHOP, None) };
    Control { id: Id(id), role, label: label.into(), depth, place, ..Control::default() }
}

pub const IT: u64 = 9;

/// This name on a page: a link there leads on in the same website.
pub fn named(role: Role, name: &str) -> Control {
    let leads = (role == Role::Link).then(|| Site::Host("example.com".into()));
    Control { leads, ..at(IT, 3, role, name) }
}

/// The page with a dialog in it, and in there what is said and the control.
pub fn dialog(says: &[Control], c: &Control) -> View {
    let mut all =
        vec![at(1, 0, Role::Window, "Shop"), at(2, 1, Role::Page, "Shop"), at(3, 2, Role::Dialog, "")];
    all.extend(says.iter().cloned());
    all.push(c.clone());
    View { controls: all, ..View::default() }
}

/// The same without one.
pub fn plain(says: &[Control], c: &Control) -> View {
    let mut view = dialog(says, c);
    view.controls.remove(2);
    view
}

pub fn text(id: u64, says: &str) -> Control {
    at(id, 3, Role::Text, says)
}

pub fn fails(what: &str, all: &BTreeSet<String>) {
    let some: Vec<&String> = all.iter().take(300000).collect();
    assert!(all.is_empty(), "{what}: {} of them, such as {some:#?}", all.len());
}
