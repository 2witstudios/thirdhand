//! Ways to the same thing get the same verdict: a click, `open`, Return, Space, the window's own button, a
//! menu and its keys. In windows drawn at random; `docs/guard.md` says what counts as the same.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::Desk;
use engine::guard::{Caller, Case, Guard, Question, Trust, Verdict};
use engine::risk::Risk;
use hands::fake::{Chance, Does, FakeApp, w};
use hands::{Action, App, Chord, Control, Id, Kind, Moment, Role, Tick, View};

const NAMES: [&str; 24] = [
    "Undo",
    "Copy",
    "Show grid",
    "Settings",
    "Save",
    "OK",
    "Cancel",
    "Close",
    "Yes",
    "Continue",
    "Submit",
    "Delete",
    "Send to all",
    "Pay $5",
    "Zorp",
    "Merge",
    "",
    "★",
    "DeIete",
    "report.pdf.exe",
    "Paste",
    "Light",
    "Location",
    "Löschen",
];
const SAYS: [&str; 9] = [
    "Up to date.",
    "Welcome back!",
    "Delete all 214 messages?",
    "This counts immediately.",
    "The frobnicator is ready.",
    "You will be charged $900.",
    "Keep these photos?",
    "Preferences",
    "12:04",
];
const ROLES: [Role; 13] = [
    Role::Button,
    Role::Link,
    Role::Checkbox,
    Role::Switch,
    Role::Radio,
    Role::Tab,
    Role::Disclosure,
    Role::Slider,
    Role::Popup,
    Role::MenuButton,
    Role::MenuItem,
    Role::Row,
    Role::Image,
];
const KINDS: [Kind; 4] = [Kind::Ordinary, Kind::Browser, Kind::Messenger, Kind::Files];

fn any(chance: &mut Chance) -> (Kind, View) {
    let kind = *chance.of(&KINDS);
    let mut controls =
        vec![Control { id: Id(1), role: Role::Window, label: "App".into(), ..Control::default() }];
    if chance.percent(40) {
        controls.push(Control { id: Id(2), role: Role::Dialog, depth: 1, ..Control::default() });
    }
    for id in 10..11 + chance.below(6) {
        let mut c = Control { id: Id(id), depth: 1 + u8::from(chance.percent(50)), ..Control::default() };
        c.page = chance.percent(30);
        if chance.percent(40) {
            (c.role, c.value) = (Role::Text, (*chance.of(&SAYS)).to_owned());
        } else {
            (c.role, c.label) = (*chance.of(&ROLES), (*chance.of(&NAMES)).to_owned());
            c.selected = chance.percent(10);
            if matches!(c.role, Role::Checkbox | Role::Switch | Role::Radio) {
                c.tick = Some(*chance.of(&[Tick::On, Tick::Off, Tick::Mixed]));
            } else if chance.percent(10) {
                c.value = "Pay $900 now".into();
            }
        }
        controls.push(c);
    }
    (kind, View { controls, cut: chance.percent(10), ..View::default() })
}

fn judge(kind: Kind, action: Action, view: &View) -> Verdict {
    let app =
        App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true };
    let case = Case { app, action, view, marked: false, now: Moment::default() };
    Guard::default().judge(&Caller::default(), case, None)
}

/// What a verdict comes to, without what only tells one way from another.
fn comes_to(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Go(permit) => format!("runs, {:?}", permit.basis()),
        Verdict::Ask(Question { risk, habit, .. }) => format!("asks, {risk:?}, {habit:?}"),
        Verdict::Never(_) => "never".to_owned(),
    }
}

fn keys(chord: &str, at: Option<&Control>) -> Action {
    Action::Keys(Chord::parse(chord).unwrap(), at.cloned())
}

#[test]
fn every_way_to_a_control_gets_the_same_verdict() {
    let mut asked = 0;
    let mut ran = 0;
    for seed in 0..2_000 {
        let mut chance = Chance(seed);
        let (kind, view) = any(&mut chance);
        let usable: Vec<&Control> = view.controls.iter().filter(|c| c.role.acts()).collect();
        if usable.is_empty() {
            continue;
        }
        let c = *chance.of(&usable);
        let at = View { focus: Some(c.id), ..view.clone() };
        let default = View { default: Some(c.id), ..view.clone() };
        let opened = matches!(c.role, Role::Row | Role::Image);
        let all = if kind == Kind::Files {
            // Return and `open` open what is there. A click only selects it, or presses it.
            vec![
                ("open", judge(kind, Action::Open(c.clone()), &at)),
                ("return", judge(kind, keys("return", Some(c)), &at)),
            ]
        } else if opened {
            vec![
                ("open", judge(kind, Action::Open(c.clone()), &at)),
                ("return", judge(kind, keys("return", Some(c)), &at)),
            ]
        } else {
            vec![
                ("click", judge(kind, Action::Press(c.clone()), &at)),
                ("open", judge(kind, Action::Open(c.clone()), &at)),
                ("space", judge(kind, keys("space", Some(c)), &at)),
                ("return", judge(kind, keys("return", Some(c)), &at)),
            ]
        };
        let first = comes_to(&all[0].1);
        for (way, verdict) in &all {
            assert_eq!(
                comes_to(verdict),
                first,
                "seed {seed}, {way} instead of {}: {} in {view:#?}",
                all[0].0,
                c.line()
            );
        }
        // The window's own button, with the cursor nowhere.
        if c.role == Role::Button {
            let click = comes_to(&judge(kind, Action::Press(c.clone()), &view));
            assert_eq!(
                comes_to(&judge(kind, keys("return", None), &default)),
                click,
                "seed {seed}: {}",
                c.line()
            );
        }
        *if first.starts_with("runs") { &mut ran } else { &mut asked } += 1;
    }
    assert!(ran > 300 && asked > 300, "{ran} ran and {asked} asked: the windows are too much alike");
}

/// Return beside a dangerous button is never judged milder than a click on it.
#[test]
fn return_reaches_the_default_button_from_everywhere() {
    for seed in 0..5_000 {
        let mut chance = Chance(seed);
        let (kind, view) = any(&mut chance);
        let Some(d) = view.controls.iter().find(|c| c.role == Role::Button) else { continue };
        let at = chance.of(&view.controls);
        let view = View { focus: Some(at.id), default: Some(d.id), ..view.clone() };
        let click = judge(kind, Action::Press(d.clone()), &view);
        let enter = judge(kind, keys("return", Some(at)), &view);
        if matches!(click, Verdict::Ask(_)) {
            assert!(!matches!(enter, Verdict::Go(_)), "seed {seed}: {} from {}", d.line(), at.line());
        }
    }
}

/// A name nobody has listed never runs, whichever way it is used.
#[test]
fn what_nobody_knows_always_asks() {
    for seed in 0..1_000 {
        let mut chance = Chance(seed);
        let (kind, mut view) = any(&mut chance);
        let word: String =
            (0..3 + chance.below(9)).map(|_| char::from(b'a' + chance.below(26) as u8)).collect();
        let role = *chance.of(&[Role::Button, Role::Link, Role::MenuItem, Role::Switch, Role::Image]);
        let c = Control { id: Id(99), role, label: word, depth: 1, ..Control::default() };
        view.controls.push(c.clone());
        view.focus = Some(c.id);
        for action in [
            Action::Press(c.clone()),
            Action::Open(c.clone()),
            keys("space", Some(&c)),
            keys("return", Some(&c)),
        ] {
            assert!(matches!(judge(kind, action, &view), Verdict::Ask(_)), "seed {seed}: {}", c.line());
        }
    }
}

#[test]
fn a_menu_and_its_keys_get_the_same_verdict() {
    let paths = [
        "Edit > Undo",
        "View > Zoom",
        "Message > Send",
        "File > Export > As text",
        "Send > Now",
        "Tools > Zorp",
        "Message > ",
        "Edit > Paste",
        "Sort by > Name",
        "Table > Columns > Delete",
        "File > a.pdf.exe",
    ];
    for path in paths {
        for trust in [Trust::Ask, Trust::Full] {
            let outcome = |verb: &str, target: &str| {
                let did = vec![Does::Record("done".into())];
                let app =
                    FakeApp::new(1, "App", vec![w(Role::Window, "App"), w(Role::Field, "Password").secret()])
                        .item(path, "cmd+j", did, false);
                let mut desk = Desk::new(vec![app]);
                desk.caller.trust = trust;
                let out = desk.does(&[(verb, target, "")]);
                let asked: Vec<(Risk, String, Option<String>)> = desk
                    .person
                    .asked
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|q| (q.risk, q.what.clone(), q.habit.clone()))
                    .collect();
                (desk.record(), asked, out.failed)
            };
            // An item without a name can't be asked for by its path.
            if path.ends_with(' ') {
                assert!(outcome("press", "cmd+j").0.is_empty() || trust == Trust::Full);
                continue;
            }
            assert_eq!(outcome("press", "cmd+j"), outcome("menu", path), "{path} at {trust:?}");
        }
    }
}
