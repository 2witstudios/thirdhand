//! What holds of every name that the guard has in its lists, in whatever window: more facts never make the answer milder,
//! every word that agrees agrees to the same, and it is the same name on a button, a link and a tab.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;
#[path = "common/ways.rs"]
mod ways;

use std::collections::BTreeSet;
use std::sync::LazyLock;

use engine::guard::{Case, Guard, Question, Verdict};
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use engine::table::Table;
use hands::{Action, App, Control, Id, Kind, Moment, Place, Role, Site, Tick, View};

const SHOP: &str = "https://example.com/";
const BANK: &str = "bank.example.org";
const WHATS: [What; 7] =
    [What::Pay, What::Delete, What::Publish, What::Send, What::Share, What::Upload, What::Install];
const RISKY: &str = include_str!("../src/words.rs");
const MORE: &str = include_str!("../src/more.rs");
const KNOWN: &str = include_str!("../src/known.rs");
const PHRASES: &str = include_str!("../src/phrases.rs");

/// The entries of every list in one of the engine's files, or of the one with this name.
fn entries(file: &'static str, list: Option<&str>) -> Vec<String> {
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

static NAMES: LazyLock<Vec<String>> = LazyLock::new(|| {
    let all: BTreeSet<String> =
        [RISKY, MORE, KNOWN, PHRASES].into_iter().flat_map(|file| entries(file, None)).collect();
    assert!(all.len() > 3_000, "{}", all.len());
    all.into_iter().collect()
});

/// One that never may do these, or never be there, and may do all else.
fn never(whats: &[Option<What>], place: Where) -> Table {
    let mut caller = Caller::at(Level::Full);
    let rule = |what: &Option<What>| Rule {
        answer: Answer::Never,
        ..common::allows(&format!("never {what:?}"), *what, place.clone())
    };
    caller.layers[0].rules = whats.iter().map(rule).collect();
    Table::new(caller, Vec::new())
}

thread_local! {
    static NEVERS: Vec<Table> = WHATS.iter().map(|what| never(&[Some(*what)], Where::AnyApp)).collect();
    static NOTHING: Table = never(&WHATS.map(Some), Where::AnyApp);
    static ASKS: Table = Table::new(common::known(Caller::default()), Vec::new());
}

/// The same at Ask.
fn asks(view: &View, action: Action) -> Verdict {
    ASKS.with(|table| judge(table, view, action))
}

fn judge(table: &Table, view: &View, action: Action) -> Verdict {
    let app = App {
        run: 1,
        name: "App".into(),
        key: "test.app".into(),
        kind: Kind::Browser,
        running: true,
        installed: true,
    };
    Guard::default().judge(table, Case { app, action, view, marked: false, now: Moment::default() }, None)
}

/// What becomes of a click: the question for it, and which kinds of step stop it where they are at never.
struct Came {
    asked: Option<Question>,
    stopped: Vec<What>,
}

fn click(view: &View, c: &Control) -> Came {
    let asked = match asks(view, Action::Press(c.clone())) {
        Verdict::Ask(question) => Some(*question),
        Verdict::Go(_) => None,
        Verdict::Never(no) => panic!("{no:?}"),
    };
    // What isn't even asked about has nothing in it that a rule for a kind of step could stop.
    let stops = |table: &Table| matches!(judge(table, view, Action::Press(c.clone())), Verdict::Never(_));
    let mut stopped = Vec::new();
    if asked.is_some() && NOTHING.with(stops) {
        NEVERS.with(|nevers| {
            stopped.extend(WHATS.iter().zip(nevers).filter(|(_, table)| stops(table)).map(|(what, _)| *what));
        });
    }
    Came { asked, stopped }
}

fn at(id: u64, depth: u8, role: Role, label: &str) -> Control {
    let place = if role == Role::Window { Place::App } else { Place::page(SHOP, None) };
    Control { id: Id(id), role, label: label.into(), depth, place, ..Control::default() }
}

const IT: u64 = 9;

/// This name on a page: a link there leads on in the same website.
fn named(role: Role, name: &str) -> Control {
    let leads = (role == Role::Link).then(|| Site::Host("example.com".into()));
    Control { leads, ..at(IT, 3, role, name) }
}

/// The page with a dialog in it, and in there what is said and the control.
fn dialog(says: &[Control], c: &Control) -> View {
    let mut all =
        vec![at(1, 0, Role::Window, "Shop"), at(2, 1, Role::Page, "Shop"), at(3, 2, Role::Dialog, "")];
    all.extend(says.iter().cloned());
    all.push(c.clone());
    View { controls: all, ..View::default() }
}

/// The same without one.
fn plain(says: &[Control], c: &Control) -> View {
    let mut view = dialog(says, c);
    view.controls.remove(2);
    view
}

fn text(id: u64, says: &str) -> Control {
    at(id, 3, Role::Text, says)
}

/// What the question says in quotes, or of money and places, which more facts may not take out of it.
fn parts(question: &Question) -> Vec<String> {
    let quoted = question.what.split('“').skip(1).filter_map(|rest| rest.split('”').next());
    let named = ["$45.00", BANK].into_iter().filter(|part| question.what.contains(part));
    quoted.chain(named).map(str::to_owned).collect()
}

fn fails(what: &str, all: &BTreeSet<String>) {
    let some: Vec<&String> = all.iter().take(30).collect();
    assert!(all.is_empty(), "{what}: {} of them, such as {some:#?}", all.len());
}

/// Whether it says something only as the whole name, or at its end: "everyone", "order".
fn alone(name: &str) -> bool {
    static ALONE: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
        let all = [RISKY, MORE].into_iter().flat_map(|file| file.split(['"', ',', '\n']));
        let marked = all.map(str::trim).filter(|e| e.starts_with(['=', '$']));
        marked.map(|e| e.trim_matches(['=', '$', '\\', ' ']).to_owned()).collect()
    });
    ALONE.contains(name)
}

/// What is left out of these: a refusal is let off by the very question it answers.
fn refuses(name: &str) -> bool {
    static REFUSES: LazyLock<Vec<String>> = LazyLock::new(|| entries(KNOWN, Some("REFUSES")));
    REFUSES.iter().any(|r| r == name)
}

/// (a) A warning, a sum, a place it leads to, a ticked box or a deed in its name: none makes the answer milder, or takes
/// something out of the question.
#[test]
fn more_facts_never_make_it_milder() {
    let mut milder = BTreeSet::new();
    for (i, name) in NAMES.iter().enumerate().filter(|(_, name)| !refuses(name)) {
        let role = [Role::Button, Role::Link, Role::Tab][i % 3];
        let base = named(role, name);
        let says = [text(4, "Summer")];
        {
            let window = [dialog, plain][i / 3 % 2];
            let before = click(&window(&says, &base), &base);
            let warned = |more: &str| ([says[0].clone(), text(5, more)].to_vec(), base.clone());
            let ticked = Control { tick: Some(Tick::On), ..at(5, 3, Role::Checkbox, "Share with everyone") };
            let mut away = base.clone();
            away.leads = Some(Site::Host(BANK.into()));
            let mut deed = base.clone();
            deed.label += " and delete account";
            let mut cases = vec![
                ("a warning", warned("This will delete your account.")),
                ("a question", warned("Pay for it now?")),
                ("a sum", warned("Total: $45.00")),
                ("a box", ([says[0].clone(), ticked].to_vec(), base.clone())),
            ];
            if !alone(name) {
                cases.push(("a deed", (says.to_vec(), deed)));
            }
            if role == Role::Link {
                cases.push(("a place", (says.to_vec(), away)));
            }
            // Two of them for each name, so that each of them comes with every kind of name.
            let turn = i / 6;
            let chosen = [turn % cases.len(), (turn + 1 + i % (cases.len() - 1)) % cases.len()];
            for (what, (says, c)) in
                cases.into_iter().enumerate().filter(|(n, _)| chosen.contains(n)).map(|(_, c)| c)
            {
                let after = click(&window(&says, &c), &c);
                let lost = |q: &Question| match &after.asked {
                    None => vec!["all of it".to_owned()],
                    // Its name is another one now.
                    Some(_) if what == "a deed" => Vec::new(),
                    Some(more) => parts(q).into_iter().filter(|part| !more.what.contains(part)).collect(),
                };
                let lost = before.asked.as_ref().map(lost).unwrap_or_default();
                let free: Vec<_> = before.stopped.iter().filter(|w| !after.stopped.contains(w)).collect();
                if !lost.is_empty() || !free.is_empty() {
                    milder.insert(format!("{role:?} {name:?} with {what}: lost {lost:?}, free {free:?}"));
                }
            }
        }
    }
    fails("milder", &milder);
}

/// (b) "OK", "Yes", "Continue" and all others that agree get one answer in one dialog. Those that say more than that are
/// held to it besides.
#[test]
fn every_word_that_agrees_agrees_to_the_same() {
    let words: BTreeSet<String> =
        ["AGREES", "NOTED"].into_iter().flat_map(|l| entries(KNOWN, Some(l))).collect();
    let mut says: Vec<String> = NAMES.iter().step_by(100).cloned().collect();
    says.extend(
        [
            "Delete account",
            "Total: $45.00",
            "Your card will be charged $45.",
            "Are you sure?",
            "Up to date",
            "",
        ]
        .map(String::from),
    );
    let mut other = BTreeSet::new();
    for says in &says {
        let come = |word: &str| {
            let c = named(Role::Button, word);
            let came = click(&dialog(&[text(4, says)], &c), &c);
            (came.asked.is_some(), came.stopped)
        };
        let ok = come("OK");
        for word in &words {
            let this = come(word);
            // "Submit" sends as well.
            let less = ok.0 && !this.0 || ok.1.iter().any(|w| !this.1.contains(w));
            let own = ["submit", "godkänn", "onayla"].contains(&word.as_str());
            if less || !own && this != ok {
                other.insert(format!("{word:?} under {says:?}: {this:?}, and OK {ok:?}"));
            }
        }
    }
    fails("not as OK", &other);
}

/// (c) What a button is stopped for by its name, a link and a tab of that name are stopped for too. All that is let off
/// there is in the lists named here.
#[test]
fn a_name_is_the_same_on_a_button_a_link_and_a_tab() {
    const DEEDS: &str = include_str!("../src/deeds.rs");
    let whole: BTreeSet<String> = [(KNOWN, "PLACES"), (DEEDS, "TITLES"), (DEEDS, "TURNS")]
        .into_iter()
        .flat_map(|(file, list)| entries(file, Some(list)))
        .collect();
    let mut free = BTreeSet::new();
    for name in NAMES.iter().filter(|name| !whole.contains(*name)) {
        let with = [format!("Quick {name}"), format!("My {name} now"), format!("Go on, {name}")];
        for name in [name, &with[name.len() % 3]] {
            let by = |role| {
                let c = named(role, name);
                click(&plain(&[], &c), &c)
            };
            let button = by(Role::Button);
            if button.stopped.is_empty() {
                continue;
            }
            for role in [Role::Link, Role::Tab] {
                let this = by(role);
                if this.stopped != button.stopped || this.asked.is_none() {
                    free.insert(format!(
                        "{role:?} {name:?}: {:?}, a button {:?}",
                        this.stopped, button.stopped
                    ));
                }
            }
        }
    }
    fails("let off", &free);
}

/// (d) Wherever a link leads is in the question, and is held to the rule for it, whatever the link is called.
#[test]
fn where_a_link_leads_is_always_told_and_held_to_its_rule() {
    let shut = never(&[None], Where::Site(Site::Host(BANK.into())));
    let mut missed = BTreeSet::new();
    for name in NAMES.iter() {
        let c = Control { leads: Some(Site::Host(BANK.into())), ..named(Role::Link, name) };
        let windows = [
            ("on a page", plain(&[], &c)),
            ("in a dialog", dialog(&[text(4, "Delete all your photos?")], &c)),
            ("beside a sum", plain(&[text(4, "Total: $45.00")], &c)),
        ];
        {
            let (what, window) = &windows[name.len() % 3];
            let on = View { focus: Some(c.id), ..window.clone() };
            for (view, action) in [
                (window, Action::Press(c.clone())),
                (window, Action::Open(c.clone())),
                (&on, ways::keys("return", Some(&c))),
            ] {
                let told = matches!(asks(view, action.clone()), Verdict::Ask(q) if q.what.contains(BANK));
                let held = matches!(judge(&shut, view, action), Verdict::Never(_));
                if !(told && held) {
                    missed.insert(format!("{name:?} {what}: told {told}, held {held}"));
                }
            }
        }
    }
    fails("not told or not held", &missed);
}
