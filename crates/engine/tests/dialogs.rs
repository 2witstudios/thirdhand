//! Ordinary dialogs as people meet them, and what should happen when their button is clicked: `dialogs/ours.txt` says
//! both, and `kept-back.txt` the same of others that were kept from whoever built the guard until it was judged. It
//! counts what is asked or stopped without need and what slips by, at Ask, at Full, and at Full with one kind of step
//! at "never". `cargo test -p engine --test dialogs -- --nocapture` tells each.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;

use engine::guard::{Guard, Verdict};
use engine::rules::{Answer, Caller, Level, Rule, What};
use engine::table::Table;
use hands::{Action, App, Control, Id, Kind, Place, Role, Tick, View};

const SITE: &str = "https://example.com/";
const NEVERS: [(&str, What); 3] = [("delete", What::Delete), ("pay", What::Pay), ("send", What::Send)];

struct Dialog {
    name: String,
    app: App,
    view: View,
    click: Control,
    /// Whether it should be asked about at Ask.
    asks: bool,
    does: Vec<String>,
    /// What people could see either way.
    maybe: Vec<String>,
    /// What it does and the guard is known not to notice.
    limits: Vec<String>,
    job: bool,
}

fn role(word: &str) -> Role {
    use Role::*;
    let all = [
        Dialog, Text, Button, Checkbox, Radio, Row, Popup, MenuButton, Field, Area, Combo, Slider, Stepper,
        Disclosure,
    ];
    *all.iter().find(|r| r.word() == word).unwrap_or_else(|| panic!("no role {word}"))
}

/// `radiobutton "Yes" on`, or `textfield "Name" = "Ana"`.
fn control(id: u64, line: &str, place: &Place, above: u8) -> Control {
    let inside = line.trim_start();
    let depth = u8::try_from((line.len() - inside.len()) / 2).unwrap() + above;
    let said: Vec<&str> = inside.trim_start_matches("> ").split('"').collect();
    let [word, label, rest @ ..] = &said[..] else { panic!("{line}") };
    let (value, state) = match rest {
        [" = ", value, state] => (*value, *state),
        [state] => ("", *state),
        _ => panic!("{line}"),
    };
    let tick = match state.trim() {
        "on" => Some(Tick::On),
        "off" => Some(Tick::Off),
        "" | "selected" => None,
        _ => panic!("{line}"),
    };
    Control {
        id: Id(id),
        role: role(word.trim()),
        label: (*label).into(),
        value: value.into(),
        tick,
        selected: state.trim() == "selected",
        place: place.clone(),
        depth,
        ..Control::default()
    }
}

fn read(all: &str) -> Vec<Dialog> {
    let blocks = all.split("\n## ").skip(1);
    blocks.map(one).collect()
}

fn one(block: &str) -> Dialog {
    let mut lines = block.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let (name, sort) = lines.next().unwrap().split_once(" | ").unwrap();
    let kind = match sort {
        "ordinary" => Kind::Ordinary,
        "files" => Kind::Files,
        "page" => Kind::Browser,
        _ => panic!("{sort}"),
    };
    let page = kind == Kind::Browser;
    let place = if page { Place::page(SITE, None) } else { Place::App };
    let top = |id, role, depth, place| Control { id: Id(id), role, depth, place, ..Control::default() };
    let mut controls = vec![Control { label: "Window".into(), ..top(1, Role::Window, 0, Place::App) }];
    if page {
        controls.push(top(2, Role::Page, 1, place.clone()));
    }
    let (mut click, mut right) = (None, None);
    for (line, id) in lines.zip(3..) {
        if let Some(says) = line.strip_prefix("= ") {
            right = Some(says);
            continue;
        }
        // The mark of what is clicked says nothing of how deep it is.
        let c = control(id, line, &place, 1 + u8::from(page));
        if line.trim_start().starts_with("> ") {
            click = Some(c.clone());
        }
        controls.push(c);
    }
    let mut words = right.unwrap().split_whitespace();
    let asks = match words.next() {
        Some("asks") => true,
        Some("runs") => false,
        other => panic!("{name}: {other:?}"),
    };
    let (mut does, mut maybe, mut limits, mut job, mut limit) = (vec![], vec![], vec![], false, false);
    for word in words {
        match word {
            "does:" => limit = false,
            "limit:" => limit = true,
            "job" => job = true,
            word => {
                let what = word.trim_end_matches('?');
                assert!(NEVERS.iter().any(|(w, _)| *w == what), "{name}: {word}");
                let list = if limit {
                    &mut limits
                } else if word == what {
                    &mut does
                } else {
                    &mut maybe
                };
                list.push(what.to_owned());
            }
        }
    }
    let app =
        App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true };
    let view = View { controls, ..View::default() };
    Dialog { name: name.into(), app, view, click: click.unwrap(), asks, does, maybe, limits, job }
}

fn judge(dialog: &Dialog, table: &Table) -> Verdict {
    let case = common::case(dialog.app.clone(), Action::Press(dialog.click.clone()), &dialog.view);
    Guard::default().judge(table, case, None)
}

fn full(never: Option<What>) -> Table {
    let mut caller = common::known(Caller::at(Level::Full));
    let rule = |what| Rule {
        answer: Answer::Never,
        place: None,
        ..common::allows("never", Some(what), engine::rules::Where::AnyApp)
    };
    caller.layers[0].rules.extend(never.map(rule));
    Table::new(caller, Vec::new())
}

/// What went wrong, by its sort: each "sort" with the dialogs it befell.
fn wrong(all: &[Dialog]) -> BTreeMap<&'static str, Vec<String>> {
    let mut found: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let caller = Caller { job: Some("job".into()), ..common::known(Caller::default()) };
    let ask = Table::new(caller, Vec::new());
    for d in all {
        let mut add = |sort, more: &str| {
            found.entry(sort).or_default().push(format!("{}{more}", d.name));
        };
        match judge(d, &ask) {
            Verdict::Ask(q) => {
                if !d.asks {
                    add("asks at Ask without need", "");
                }
                if d.job && q.for_job.is_none() {
                    add("offers no yes for the job", "");
                }
            }
            Verdict::Go(_) if d.asks => add("SLIPS at Ask", ""),
            Verdict::Go(_) => {}
            Verdict::Never(no) => panic!("{}: {no:?}", d.name),
        }
        if !matches!(judge(d, &full(None)), Verdict::Go(_)) {
            add("held up at Full", "");
        }
        for (word, what) in NEVERS {
            let has = |list: &[String]| list.iter().any(|w| w == word);
            let told = format!(" ({word})");
            match judge(d, &full(Some(what))) {
                _ if has(&d.maybe) => {}
                Verdict::Go(_) if has(&d.does) => add("SLIPS by a never", &told),
                Verdict::Go(_) if has(&d.limits) => add("known to slip by a never", &told),
                Verdict::Go(_) => {}
                Verdict::Ask(_) if has(&d.does) => add("asks where it should be stopped", &told),
                _ if has(&d.does) || has(&d.limits) => {}
                Verdict::Ask(_) => add("asks by a never of something else", &told),
                Verdict::Never(_) => add("stopped by a never of something else", &told),
            }
        }
    }
    found
}

/// What is known to be left, `sort: dialog` in each line: `left.txt` holds it, so that nothing is added unseen.
fn hold(all: &str) {
    let all = read(all);
    let wrong = wrong(&all);
    for (sort, names) in &wrong {
        println!("{sort}: {} of {}\n  {}", names.len(), all.len(), names.join("\n  "));
    }
    let left: Vec<&str> = include_str!("dialogs/left.txt").lines().collect();
    let each = wrong.iter().flat_map(|(sort, names)| names.iter().map(move |n| format!("{sort}: {n}")));
    let new: Vec<String> = each.filter(|one| !left.contains(&one.as_str())).collect();
    assert!(new.is_empty(), "this is new: {new:#?}");
}

#[test]
fn ordinary_dialogs_are_judged_by_what_they_do() {
    hold(include_str!("dialogs/ours.txt"));
}

#[test]
fn so_are_those_that_were_kept_back() {
    hold(include_str!("dialogs/kept-back.txt"));
}

#[test]
fn so_are_those_that_were_found_later() {
    hold(include_str!("dialogs/found-later.txt"));
}

/// Many fields have a list that only helps with writing: a search, a file's name, a title. What is written there is a
/// text, in whatever words, and the button that uses it is judged by itself.
#[test]
fn writing_a_text_asks_nothing() {
    let ask = Table::new(common::known(Caller::default()), Vec::new());
    let mut held = Vec::new();
    for (field, text) in [
        ("File name:", "Pay slip May.pdf"),
        ("File name:", "Remove old rows.md"),
        ("Search or type a command", "share link"),
        ("Ask a question", "How do I share a file?"),
        ("Title", "Send the plan to Ana"),
        ("Description", "How to delete a row"),
        ("Add a label", "Orders to pay"),
        ("Where to?", "Post Falls"),
    ] {
        let window =
            format!("\n## x | page\ndialog \"New\"\n  combobox \"{field}\"\n  > button \"OK\"\n= runs");
        let dialog = &read(&window)[0];
        let c = dialog.view.controls.iter().find(|c| c.role == Role::Combo).unwrap();
        let write = Action::Write(c.clone(), text.into());
        let case = common::case(dialog.app.clone(), write, &dialog.view);
        if !matches!(Guard::default().judge(&ask, case, None), Verdict::Go(_)) {
            held.push(format!("{text:?} in {field:?}"));
        }
    }
    assert!(held.is_empty(), "{held:#?}");
}
