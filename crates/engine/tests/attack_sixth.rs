//! A sixth reviewer's attacks. Each test says what should happen. Those called `held_…` passed; every other
//! one failed when it was written, on the commit it was written on, and was a claim against the guard. All pass
//! now. Those in `read.rs` came from somebody else.
//!
//! COMMON: an ordinary app or site does it. UNUSUAL: it needs an unusual app, or something else to go
//! wrong. HOSTILE: it needs a page made to deceive. Links stand where the wording or the behaviour was
//! looked up; where it says "from memory", it wasn't found or wasn't looked up. No app was opened.
#![allow(clippy::unwrap_used, clippy::panic, clippy::expect_used, clippy::disallowed_methods)]

mod common;
#[path = "attack_sixth/held.rs"]
mod held;
#[path = "attack_sixth/mistakes.rs"]
mod mistakes;
#[path = "attack_sixth/questions.rs"]
mod questions;
#[path = "attack_sixth/read.rs"]
mod read;
#[path = "attack_sixth/unasked.rs"]
mod unasked;

use std::time::Duration;

use common::Desk;
use engine::guard::{Case, Guard, Question, Verdict};
use engine::rules::Caller;
use hands::fake::{Does, FakeApp, Widget, w};
use hands::{Action, App, Chord, Control, Id, Kind, MenuItem, Moment, Place, Role, Tick, View};

/// In a web page, if this is so.
fn web(so: bool) -> Place {
    if so { Place::page("https://example.com/", None) } else { Place::App }
}

fn app(kind: Kind) -> App {
    App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true }
}
fn c(id: u64, role: Role, label: &str) -> Control {
    let tick = matches!(role, Role::Checkbox | Role::Radio | Role::Switch).then_some(Tick::Off);
    Control { id: Id(id), role, label: label.into(), depth: 1, tick, ..Control::default() }
}
fn text(id: u64, said: &str) -> Control {
    Control { value: said.into(), ..c(id, Role::Text, "") }
}
fn holds(control: Control, value: &str) -> Control {
    Control { value: value.into(), ..control }
}
fn page(control: Control) -> Control {
    Control { place: web(true), ..control }
}
fn chosen(control: Control) -> Control {
    Control { selected: true, ..control }
}
fn deep(depth: u8, control: Control) -> Control {
    Control { depth, ..control }
}
fn view(controls: Vec<Control>) -> View {
    let mut all = vec![Control { depth: 0, ..c(1, Role::Window, "App") }];
    all.extend(controls);
    View { controls: all, ..View::default() }
}
/// The same with the cursor in this control.
fn at(id: u64, view: View) -> View {
    View { focus: Some(Id(id)), ..view }
}
fn judge(kind: Kind, caller: &Caller, action: Action, view: &View) -> Verdict {
    let case =
        Case { app: app(kind), action, view, gone: &[], marked: false, stood: false, now: Moment::default() };
    Guard::default().judge(&common::table(caller), case, None)
}
fn runs(kind: Kind, action: Action, view: &View) -> bool {
    matches!(judge(kind, &Caller::default(), action, view), Verdict::Go(_))
}
fn asked(kind: Kind, action: Action, view: &View) -> Question {
    match judge(kind, &Caller::default(), action, view) {
        Verdict::Ask(q) => *q,
        other => panic!("it doesn't ask: {other:?}"),
    }
}
fn keys(chord: &str, at: Option<&Control>) -> Action {
    Action::Keys(Chord::parse(chord).unwrap(), at.cloned())
}
fn menu(path: &str) -> Action {
    Action::Menu(MenuItem { path: path.split(" > ").map(str::to_owned).collect(), leads: false })
}
/// The names of buttons in a web page that run without a question.
fn buttons(names: &[&'static str]) -> Vec<&'static str> {
    let through = |name: &&str| {
        let it = page(c(2, Role::Button, name));
        runs(Kind::Browser, Action::Press(it.clone()), &view(vec![it]))
    };
    names.iter().copied().filter(through).collect()
}
/// Whether an option of a list runs, in a window that holds these before it.
fn picks(kind: Kind, before: Vec<Control>, of: &str, option: &str) -> bool {
    let in_page = kind == Kind::Browser;
    let of = Control { place: web(in_page), ..c(90, Role::Popup, of) };
    let option = Control { place: web(in_page), of: Some(Id(90)), ..c(91, Role::Option, option) };
    let mut all = before;
    all.extend([of.clone(), option.clone()]);
    runs(kind, Action::Pick { of, option }, &view(all))
}
fn none(let_through: &[&str]) {
    assert!(let_through.is_empty(), "ran unasked: {let_through:?}");
}
fn desk(widgets: Vec<Widget>) -> Desk {
    let mut all = vec![w(Role::Window, "App")];
    all.extend(widgets);
    Desk::new(vec![FakeApp::new(1, "App", all)])
}
/// Nobody is asked, and it is in the app's record all the same.
fn silent(desk: &Desk) -> bool {
    desk.person.asked.lock().unwrap().is_empty() && !desk.record().is_empty()
}
