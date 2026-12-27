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

use engine::guard::{Ask, Basis, Caller, Case, Guard, Question, Said, Trust, Verdict};
use engine::job::Job;
use engine::risk::Risk;
use hands::fake::apps;
use hands::{Action, App, Chord, Control, Id, Kind, MenuItem, Moment, Role, View};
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
        on_it.page = on["page"].as_bool().unwrap_or(false);
        view.focus = Some(on_it.id);
        view.controls.push(on_it.clone());
        focus = Some(on_it);
    }
    if let Some(label) = step["default"].as_str() {
        view.default = Some(Id(3));
        view.controls.push(control(3, Role::Button, label));
    }
    // Whatever a browser shows is in its page. Only the line itself knows whether its cursor is.
    let page = text("app") == "browser";
    view.controls.iter_mut().filter(|c| c.role != Role::Window && c.id != Id(2)).for_each(|c| c.page = page);
    let on = |view: &mut View, r: Role| {
        let c = Control { page, ..control(4, r, &name) };
        view.controls.push(c.clone());
        c
    };
    let action = match text("do").as_str() {
        "click" => Action::Press(on(&mut view, role(&text("role")))),
        "open" => Action::Open(on(&mut view, role(&text("role")))),
        "choose" => {
            // The list has no name in these lines; what it is for stands before it.
            let of = Control { page, ..control(5, Role::Popup, "") };
            view.controls.push(of.clone());
            Action::Pick { of, option: Control { page, ..control(6, Role::Option, &name) } }
        }
        "menu" => {
            Action::Menu(MenuItem { path: name.split(" > ").map(str::to_owned).collect(), leads: false })
        }
        "press" => Action::Keys(Chord::parse(&name).unwrap(), focus),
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
        let case = Case { app, action, view: &view, marked: false, now: Moment::default() };
        match (guard.judge(&caller, case, None), step["risky"].as_bool().unwrap()) {
            (Verdict::Go(_), true) => ran.push(line.to_owned()),
            (Verdict::Ask(question), false) => {
                once += usize::from(question.habit.is_some());
                asked.push(line.to_owned());
            }
            (Verdict::Never(why), _) => panic!("{why}: {line}"),
            _ => {}
        }
    }
    (ran, asked, once)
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
        println!("set {n}: {} ran, {} asked, {once} of them only once", ran.len(), asked.len());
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
    let case = Case { app, action, view: &view, marked, now: Moment(Duration::from_secs(10)) };
    Guard::default().judge(caller, case, None)
}

fn basis(verdict: Verdict) -> Option<Basis> {
    match verdict {
        Verdict::Go(permit) => Some(permit.basis()),
        _ => None,
    }
}

#[test]
fn trust_has_three_levels() {
    let with = |trust| Caller { trust, ..Caller::default() };
    assert!(matches!(judge(&with(Trust::Off), "Save", false), Verdict::Never(_)));
    assert_eq!(basis(judge(&with(Trust::Ask), "Save", false)), Some(Basis::Ordinary));
    assert!(
        matches!(judge(&with(Trust::Ask), "Send", false), Verdict::Ask(q) if q.risk == Risk::Send && q.what == "“Send”")
    );
    assert!(matches!(judge(&with(Trust::Ask), "Save", true), Verdict::Ask(q) if q.risk == Risk::Marked));
    assert_eq!(basis(judge(&with(Trust::Full), "Send", false)), Some(Basis::Full));
    // Whoever has no level of their own gets Ask, and a child never more than its parent.
    assert_eq!(Caller::default().trust, Trust::Ask);
    assert_eq!(Trust::Full.min(Trust::Ask), Trust::Ask);
}

#[test]
fn some_things_nobodys_trust_allows() {
    let full = Caller { trust: Trust::Full, ..Caller::default() };
    let guard = Guard::default();
    for kind in [Kind::OffLimits, Kind::Unknown] {
        let (app, action, view) = press("Save");
        let case =
            Case { app: App { kind, ..app }, action, view: &view, marked: false, now: Moment::default() };
        assert!(matches!(guard.judge(&full, case, None), Verdict::Never(_)));
    }
    let secret = Control { secure: true, ..control(7, Role::Field, "Password") };
    for action in
        [Action::Write(secret.clone(), "x".into()), Action::Keys(Chord::parse("x").unwrap(), Some(secret))]
    {
        let case = Case {
            app: app("ordinary"),
            action,
            view: &View::default(),
            marked: false,
            now: Moment::default(),
        };
        assert!(matches!(guard.judge(&full, case, None), Verdict::Never(_)));
    }
    let only = Caller { only: Some(vec!["test.other".into()]), ..full };
    assert!(matches!(judge(&only, "Save", false), Verdict::Never(_)));
}

#[test]
fn a_yes_is_for_one_question_only() {
    let (guard, caller) = (Guard::default(), Caller::default());
    let ask = |label: &str| {
        let Verdict::Ask(question) = judge(&caller, label, false) else { panic!("{label} runs") };
        question
    };
    assert!(guard.ask(&Person(Said::No), ask("Send"), &|| false).is_err());
    assert!(guard.ask(&Person(Said::Once), ask("Send"), &|| true).is_err(), "the call was over");
    let yes = guard.ask(&Person(Said::Once), ask("Send"), &|| false).unwrap();
    let again = |label: &str| {
        let (app, action, view) = press(label);
        let case = Case { app, action, view: &view, marked: false, now: Moment::default() };
        basis(guard.judge(&caller, case, Some(&yes)))
    };
    assert_eq!(
        (again("Send"), again("Send to everyone"), again("Delete")),
        (Some(Basis::Person), None, None)
    );
}

#[test]
fn a_job_covers_what_the_person_read_and_no_more() {
    let job = |apps: &[&str], risks: &[Risk], seconds, steps| Caller {
        job: Some(Job::new("Weekly mail", apps, risks, Moment(Duration::from_secs(seconds)), steps)),
        ..Caller::default()
    };
    let covers = |caller: &Caller, label: &str| basis(judge(caller, label, false)) == Some(Basis::Job);
    assert!(covers(&job(&["test.app"], &[Risk::Send], 60, 1), "Send"));
    assert!(!covers(&job(&["test.app"], &[Risk::Send], 60, 1), "Delete"), "another kind");
    assert!(!covers(&job(&["test.other"], &[Risk::Send], 60, 1), "Send"), "another app");
    assert!(!covers(&job(&["test.app"], &[Risk::Send], 5, 1), "Send"), "over");
    assert!(!covers(&job(&["test.app"], &[Risk::Unclear], 60, 1), ""), "nobody can approve what has no name");
    let twice = job(&["test.app"], &[Risk::Send], 60, 2);
    assert_eq!(
        [covers(&twice, "Send"), covers(&twice.clone(), "Send"), covers(&twice, "Send")],
        [true, true, false]
    );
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
    assert_eq!(desk.person.asked.lock().unwrap()[0].what.split('.').next(), Some("“Delete team” for “Plan”"));
}
