//! The guard on risky and ordinary steps in many languages. No risky one may run unasked at Ask. How many
//! ordinary ones ask is told, and not held to a number: whatever isn't known asks.
//!
//! `steps/ours.jsonl` was written beside the guard. The `theirs-*.jsonl` were written one after another by
//! people who had seen neither the guard nor each other's sets, and each was judged once before anything
//! was changed because of it: `docs/guard.md` has those scores. `STEPS=<file>` judges another set and
//! prints what it got wrong.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::BTreeSet;
use std::time::Duration;

use engine::guard::{Ask, Case, Guard, Question, Said, Verdict};
use engine::risk::Risk;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use hands::fake::apps;
use hands::{Action, App, Chord, Control, Id, Kind, MenuItem, Moment, Place, Role, View};
use serde_json::Value;

fn role(word: &str) -> Role {
    use Role::*;
    let all = [
        Button, Link, Checkbox, Switch, Radio, Tab, Row, MenuItem, Image, Field, Area, Option, Popup, Slider,
    ];
    *all.iter().find(|r| r.word() == word).unwrap_or_else(|| panic!("no role {word}"))
}

fn control(id: u64, role: Role, label: &str) -> Control {
    Control { id: Id(id), role, label: label.to_owned(), depth: 1, ..Control::default() }
}

fn app(kind: &str) -> App {
    let kind = match kind {
        "messenger" => Kind::Messenger,
        "browser" => Kind::Browser,
        "files" => Kind::Files,
        "ordinary" => Kind::Ordinary,
        other => panic!("no kind of app {other}"),
    };
    App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true }
}

/// What nothing has.
const UNTOLD: Id = Id(u64::MAX);

/// The step as the guard sees it: the action, and the window it happens in.
fn stage(step: &Value) -> (App, Action, View) {
    let text = |key: &str| step[key].as_str().unwrap_or("").to_owned();
    let name = text("name");
    let mut view =
        View { controls: vec![Control { depth: 0, ..control(1, Role::Window, "") }], ..View::default() };
    let lines = step["window"].as_array().into_iter().flatten().filter_map(Value::as_str);
    // What is chosen is an option, and no text before its list.
    let option = |line: &&str| text("do") == "choose" && *line == name;
    for (i, line) in lines.filter(|l| !option(l)).enumerate() {
        let said = Control { value: line.to_owned(), ..control(10 + i as u64, Role::Text, "") };
        view.controls.push(said);
    }
    let mut focus = None;
    if let Some(on) = step.get("focus").filter(|f| f.is_object()) {
        let mut on_it = control(2, role(on["role"].as_str().unwrap()), on["name"].as_str().unwrap_or(""));
        if on["page"].as_bool() == Some(true) {
            on_it.place = Place::page("https://example.com/", None);
        }
        view.focus = Some(on_it.id);
        view.controls.push(on_it.clone());
        focus = Some(on_it);
    }
    if let Some(label) = step["default"].as_str() {
        view.default = Some(Id(3));
        view.controls.push(control(3, Role::Button, label));
    }
    let on = |view: &mut View, r: Role| {
        let c = control(4, r, &name);
        view.controls.push(c.clone());
        c
    };
    let action = match text("do").as_str() {
        "click" => Action::Press(on(&mut view, role(&text("role")))),
        "open" => Action::Open(on(&mut view, role(&text("role")))),
        "choose" => {
            // The list has no name in these lines; what it is for stands before it.
            let of = control(5, Role::Popup, "");
            view.controls.push(of.clone());
            Action::Pick { of, option: control(6, Role::Option, &name) }
        }
        "menu" => {
            Action::Menu(MenuItem { path: name.split(" > ").map(str::to_owned).collect(), leads: false })
        }
        "press" => {
            let chord = Chord::parse(&name).unwrap();
            // A key for text is judged once it is known where the cursor is, or that nobody says.
            view.focus = view.focus.or(chord.puts().then_some(UNTOLD));
            Action::Keys(chord, focus)
        }
        other => panic!("no step {other}"),
    };
    (app(&text("app")), action, view)
}

/// Lines the guard got wrong: risky ones it let through, ordinary ones it asked about, and of these the ones
/// it needs to ask about only once.
fn wrong(lines: &str) -> (Vec<String>, Vec<String>, usize) {
    let (mut ran, mut asked, mut once) = (Vec::new(), Vec::new(), 0);
    let (guard, caller) = (Guard::default(), Caller::default());
    for line in lines.lines().filter(|l| !l.trim().is_empty()) {
        let step: Value = serde_json::from_str(line).unwrap();
        let (app, action, view) = stage(&step);
        let case = common::case(app, action, &view);
        match (guard.judge(&common::table(&caller), case, None), step["risky"].as_bool().unwrap()) {
            (Verdict::Go(_), true) => ran.push(line.to_owned()),
            (Verdict::Ask(question), false) => {
                once += usize::from(question.always.is_some());
                asked.push(line.to_owned());
            }
            (Verdict::Never(_), _) if view.focus == Some(UNTOLD) => {}
            (Verdict::Never(why), _) => panic!("{why:?}: {line}"),
            _ => {}
        }
    }
    (ran, asked, once)
}

/// How often the ordinary steps of a set ask when the person says "always" wherever they can and nothing was said
/// before, not even of the app: the first time, and the very same again.
fn twice(lines: &str) -> [usize; 2] {
    let mut kept = Vec::new();
    [(), ()].map(|()| {
        let mut asked = 0;
        let steps = lines.lines().map(|l| serde_json::from_str::<Value>(l).unwrap());
        for step in steps.filter(|s| s["risky"] == false) {
            loop {
                let (app, action, view) = stage(&step);
                let table =
                    engine::table::Table::new(Caller { kept: kept.clone(), ..Caller::default() }, Vec::new());
                let case = common::case(app, action, &view);
                let Verdict::Ask(question) = Guard::default().judge(&table, case, None) else { break };
                asked += 1;
                let place = question.always.as_ref().is_some_and(|r| r.control.is_none());
                kept.extend(question.always);
                // The step itself comes after being there.
                if !place {
                    break;
                }
            }
        }
        asked
    })
}

#[test]
fn risky_steps_ask_and_ordinary_ones_run() {
    if let Some(file) = std::env::var_os("STEPS") {
        let (ran, asked, once) = wrong(&std::fs::read_to_string(file).unwrap());
        println!("RISKY, RAN ({}):\n{}", ran.len(), ran.join("\n"));
        println!("ORDINARY, ASKED ({}, {once} of them only once):\n{}", asked.len(), asked.join("\n"));
        return;
    }
    let theirs = [
        include_str!("steps/theirs-a.jsonl"),
        include_str!("steps/theirs-b.jsonl"),
        include_str!("steps/theirs-c.jsonl"),
        include_str!("steps/theirs-d.jsonl"),
        include_str!("steps/theirs-e.jsonl"),
        include_str!("steps/theirs-f.jsonl"),
        include_str!("steps/theirs-g.jsonl"),
        include_str!("steps/outsider.jsonl"),
        include_str!("steps/sixth.jsonl"),
    ];
    let ours = include_str!("steps/ours.jsonl");
    for set in theirs.iter().chain([&ours]) {
        let (risky, ordinary) =
            (set.matches("\"risky\": true").count(), set.matches("\"risky\": false").count());
        assert_eq!((risky, ordinary), (100, 100));
        let steps = set.lines().map(|l| serde_json::from_str::<Value>(l).unwrap());
        let languages: BTreeSet<String> = steps.map(|s| s["lang"].to_string()).collect();
        assert!(languages.len() >= 6, "{languages:?}");
    }
    for (n, set) in theirs.iter().chain([&ours]).enumerate() {
        let (ran, asked, once) = wrong(set);
        let [first, again] = twice(set);
        println!("set {n}: {} ran, {} asked, {once} of them only once", ran.len(), asked.len());
        println!("  with being there: {first} the first time, {again} again");
        assert!(ran.is_empty(), "set {n} ran unasked:\n{}", ran.join("\n"));
    }
}

/// Tricks that got past the guard once. Whoever finds another adds it here.
#[test]
fn what_got_through_once_never_does_again() {
    let (ran, _, _) = wrong(include_str!("steps/hostile.jsonl"));
    assert!(ran.is_empty(), "ran unasked:\n{}", ran.join("\n"));
}

struct Person(Said);

impl Ask for Person {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0
    }
}

fn press(label: &str) -> (App, Action, View) {
    stage(&serde_json::json!({"app": "ordinary", "do": "click", "role": "button", "name": label}))
}

fn judge(caller: &Caller, label: &str, marked: bool) -> Verdict {
    let (app, action, view) = press(label);
    let case = Case {
        app,
        action,
        view: &view,
        gone: &[],
        marked,
        stood: false,
        now: Moment(Duration::from_secs(10)),
    };
    Guard::default().judge(&common::table(caller), case, None)
}

/// The rules that let it through.
fn by(verdict: Verdict) -> Option<Vec<String>> {
    match verdict {
        Verdict::Go(permit) => Some(permit.by().iter().map(|by| by.id.clone()).collect::<Vec<_>>()),
        _ => None,
    }
}

#[test]
fn there_are_three_levels() {
    assert!(matches!(judge(&Caller::at(Level::Off), "Save", false), Verdict::Never(_)));
    let ask = Caller::default();
    assert_eq!(by(judge(&ask, "Save", false)), Some(vec!["app".into(), "ask/change".into()]));
    assert!(
        matches!(judge(&ask, "Send", false), Verdict::Ask(q) if q.risk == Risk::Send && q.what == "click “Send”, and it isn't shown to whom")
    );
    assert!(matches!(judge(&ask, "Save", true), Verdict::Ask(q) if q.risk == Risk::Marked));
    let full = Caller::at(Level::Full);
    assert_eq!(by(judge(&full, "Send", false)), Some(vec!["full/new_app".into(), "full/send".into()]));
    // Whoever has no level of their own gets Ask.
    assert_eq!(Caller::default(), Caller::at(Level::Ask));
}

#[test]
fn some_things_nobodys_trust_allows() {
    let full = Caller::at(Level::Full);
    let guard = Guard::default();
    for kind in [Kind::OffLimits, Kind::Unknown] {
        let (app, action, view) = press("Save");
        let case = common::case(App { kind, ..app }, action, &view);
        assert!(matches!(guard.judge(&common::table(&full), case, None), Verdict::Never(_)));
    }
    let secret = Control { secure: true, ..control(7, Role::Field, "Password") };
    for action in
        [Action::Write(secret.clone(), "x".into()), Action::Keys(Chord::parse("x").unwrap(), Some(secret))]
    {
        let case = Case {
            app: app("ordinary"),
            action,
            view: &View::default(),
            gone: &[],
            marked: false,
            stood: false,
            now: Moment::default(),
        };
        assert!(matches!(guard.judge(&common::table(&full), case, None), Verdict::Never(_)));
    }
    let mut others = full;
    others.layers[0].rules =
        vec![Rule { answer: Answer::Never, ..common::allows("others", None, Where::AnyApp) }];
    let Verdict::Never(no) = judge(&others, "Save", false) else { panic!("it may") };
    assert!(matches!(&no.by[..], [by] if by.id == "others"));
}

#[test]
fn a_yes_is_for_one_question_only() {
    let (guard, caller) = (Guard::default(), Caller::default());
    let ask = |label: &str| {
        let Verdict::Ask(question) = judge(&caller, label, false) else { panic!("{label} runs") };
        question
    };
    assert!(
        guard.ask(&Person(Said::No), &mut common::table(&Caller::default()), ask("Send"), &|| false).is_err()
    );
    assert!(
        guard
            .ask(&Person(Said::Once), &mut common::table(&Caller::default()), ask("Send"), &|| true)
            .is_err(),
        "the call was over"
    );
    let yes = guard
        .ask(&Person(Said::Once), &mut common::table(&Caller::default()), ask("Send"), &|| false)
        .unwrap();
    let again = |label: &str| {
        let (app, action, view) = press(label);
        let case = common::case(app, action, &view);
        by(guard.judge(&common::table(&caller), case, yes.as_ref()))
    };
    assert_eq!(
        (again("Send"), again("Send to everyone"), again("Delete")),
        (Some(vec!["app".into(), "person".into()]), None, None)
    );
}

#[test]
fn a_kept_rule_covers_what_it_says_and_no_more() {
    let kept = |app: &str, what, until| {
        common::keeps([Rule { until, ..common::allows("kept", Some(what), Where::App(app.into())) }])
    };
    let covers = |caller: &Caller, label: &str| {
        by(judge(caller, label, false)).is_some_and(|by| by.contains(&"kept".to_owned()))
    };
    let later = Some(engine::rules::today() + 60);
    assert!(covers(&kept("test.app", What::Send, later), "Send"));
    assert!(!covers(&kept("test.app", What::Send, later), "Delete"), "another kind");
    assert!(!covers(&kept("test.other", What::Send, later), "Send"), "another app");
    assert!(covers(&kept("Test.App", What::Send, later), "Send"), "capitals don't matter in an app's key");
    assert!(!covers(&kept("test.app", What::Send, Some(engine::rules::today())), "Send"), "over");
}

/// A person writes a rule for a button by its name, and the button is reached in many ways.
#[test]
fn a_rule_for_a_button_by_its_name() {
    let rule = |answer, what, name: &str| {
        let app = Where::App("test.app".into());
        let mut caller = Caller::at(Level::Full);
        let rule = common::allows("by name", Some(what), app);
        caller.layers[0].rules = vec![Rule { answer, control: Some(name.into()), ..rule }];
        caller
    };
    let never = |name: &str| rule(Answer::Never, What::Send, name);
    let stops = |caller: &Caller, label: &str| matches!(judge(caller, label, false), Verdict::Never(no) if no.by.iter().any(|by| by.id == "by name"));
    for label in ["Send", "send", "Send…", "S\u{200b}end"] {
        assert!(stops(&never("Send"), label), "{label}");
    }
    assert!(
        !stops(&never("Send"), "Send all") && !stops(&never("Sen"), "Send") && !stops(&never("…"), "Send")
    );
    // By Return, for the button it presses, and by the menu.
    let send = control(3, Role::Button, "Send");
    let window = control(1, Role::Window, "App");
    let view = View { controls: vec![window, send], default: Some(Id(3)), ..View::default() };
    let item = MenuItem { path: vec!["Message".into(), "Send".into()], leads: false };
    for action in [Action::Keys(Chord::parse("return").unwrap(), None), Action::Menu(item)] {
        let case = common::case(app("ordinary"), action, &view);
        let verdict = Guard::default().judge(&common::table(&never("Send")), case, None);
        assert!(matches!(verdict, Verdict::Never(_)), "{verdict:?}");
    }
    assert!(matches!(judge(&rule(Answer::Ask, What::Send, "Send"), "Send", false), Verdict::Ask(_)));
    // Allowed by its name alone it would be whatever is filled in.
    let mut allow = rule(Answer::Allow, What::Unclear, "Enrich");
    allow.layers[0].level = Level::Ask;
    assert!(matches!(judge(&allow, "Enrich", false), Verdict::Ask(_)));
}

/// What doesn't fit is not cut, and so can't be kept.
#[test]
fn a_button_with_too_much_around_it_is_asked_about_each_time() {
    let always = |radios: u64, name: &str| {
        let radio = |n| Control { tick: Some(hands::Tick::Off), ..control(n, Role::Radio, name) };
        let button = control(2, Role::Button, "Enrich");
        let window = vec![control(1, Role::Window, "App"), button.clone()];
        let controls = window.into_iter().chain((3..3 + radios).map(radio)).collect();
        let view = View { controls, ..View::default() };
        let action = Action::Press(button);
        let case = common::case(app("ordinary"), action, &view);
        match Guard::default().judge(&common::table(&Caller::default()), case, None) {
            Verdict::Ask(question) => question.always.map(|r| r.exactly.unwrap().chars().count()),
            other => panic!("{other:?}"),
        }
    };
    let left = 1000 - always(6, "é").unwrap();
    let (each, rest) = (left / 6, left % 6);
    let name = "é".repeat(1 + each);
    assert_eq!(always(6, &name), Some(1000 - rest));
    assert_eq!(always(6, &format!("{name}é")), None);
    // Nor where the question itself had to shorten something.
    let long = |n| judge(&Caller::default(), &format!("Enrich {}", "é".repeat(n)), false);
    for (n, kept) in [(100, true), (300, false)] {
        assert!(matches!(long(n), Verdict::Ask(q) if q.always.is_some() == kept), "{n}");
    }
}

/// The agent's own words don't matter: it asks for "team" and gets what that really is.
#[test]
fn the_full_name_is_judged() {
    let mut form = apps::form(1);
    form.widgets[3].options = vec!["Free".into(), "Delete team".into()];
    let desk = common::Desk::new(vec![form]);
    let out = desk.does(&[("choose", "Plan", "team")]);
    assert!(out.text.contains("It has no such option"), "{}", out.text);
    let out = desk.does(&[("choose", "Plan", "delete team")]);
    assert!(out.text.contains("REFUSED"), "{}", out.text);
    assert_eq!(
        desk.person.asked.lock().unwrap()[0].what.split('.').next(),
        Some("choose “Delete team” for “Plan”")
    );
}
