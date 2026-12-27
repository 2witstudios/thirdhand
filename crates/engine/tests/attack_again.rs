//! Ways past the second guard, found by a hostile reviewer. Each test says what should happen, and all of it
//! does now. Tests called `held_…` are attacks that didn't work.
//!
//! Above each stands how likely it is: COMMON (does harm in a common app), UNUSUAL (needs an unusual app,
//! or something else to go wrong), HOSTILE (needs a hostile app or page). The names and screens of real
//! apps are from memory. No app was opened for this.
#![allow(clippy::unwrap_used, clippy::panic, clippy::expect_used)]

mod common;
#[path = "attack_again/covers.rs"]
mod covers;
#[path = "attack_again/unasked.rs"]
mod unasked;
#[path = "attack_again/words.rs"]
mod words;

use std::sync::Arc;
use std::time::Duration;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Case, Guard, Question, Said, Verdict};
use engine::risk::Risk;
use engine::rules::{Caller, Level, What};
use hands::fake::{Does, Fake, FakeApp, Widget, World, w};
use hands::{Action, App, Chord, Control, Id, Kind, MenuItem, Moment, Place, Role, Tick, View};
use serde_json::{Value, json};

/// In a web page, if this is so.
fn web(so: bool) -> Place {
    if so { Place::page("https://example.com/", None) } else { Place::App }
}

fn app(kind: Kind) -> App {
    App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true }
}
fn c(id: u64, role: Role, label: &str) -> Control {
    Control { id: Id(id), role, label: label.into(), depth: 1, ..Control::default() }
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
fn view(controls: Vec<Control>, focus: Option<u64>) -> View {
    let mut all = vec![Control { depth: 0, ..c(1, Role::Window, "App") }];
    all.extend(controls);
    View { controls: all, focus: focus.map(Id), ..View::default() }
}
fn full() -> Caller {
    Caller::at(Level::Full)
}
fn with_job(risk: Risk) -> Caller {
    let what = |risk: &Risk| match risk {
        Risk::Send => What::Send,
        Risk::Delete => What::Delete,
        Risk::Pay => What::Pay,
        Risk::Publish => What::Publish,
        other => panic!("{other:?}"),
    };
    common::may("test.app", &[risk].iter().map(what).collect::<Vec<_>>())
}
fn judge(kind: Kind, caller: &Caller, action: Action, view: &View) -> Verdict {
    let case =
        Case { app: app(kind), action, view, gone: &[], marked: false, stood: false, now: Moment::default() };
    Guard::default().judge(&common::table(caller), case, None)
}
/// Whether it would be done without a question.
fn runs(kind: Kind, caller: &Caller, action: Action, view: &View) -> bool {
    matches!(judge(kind, caller, action, view), Verdict::Go(_))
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
/// Whether keys run at Ask, with the cursor in this control.
fn pressed(kind: Kind, chord: &str, at: &Control) -> bool {
    runs(kind, &Caller::default(), keys(chord, Some(at)), &view(vec![at.clone()], Some(at.id.0)))
}
/// The names that a click on a control of this sort runs without a question, in a window that says this.
fn clicked(kind: Kind, role: Role, says: &[&str], names: &[&'static str]) -> Vec<&'static str> {
    let through = |name: &&str| {
        let it = Control { place: web(kind == Kind::Browser), ..c(2, role, name) };
        let mut all: Vec<Control> = (10..).zip(says).map(|(i, s)| text(i, s)).collect();
        all.push(it.clone());
        runs(kind, &Caller::default(), Action::Press(it), &view(all, None))
    };
    names.iter().copied().filter(through).collect()
}
/// The options that are picked without a question.
fn picked(of: &str, names: &[&'static str]) -> Vec<&'static str> {
    let through = |name: &&str| {
        let of = page(c(2, Role::Popup, of));
        let option = page(Control { of: Some(Id(2)), ..c(3, Role::Option, name) });
        let all = view(vec![of.clone(), option.clone()], None);
        runs(Kind::Browser, &Caller::default(), Action::Pick { of, option }, &all)
    };
    names.iter().copied().filter(through).collect()
}
fn chosen(paths: &[&'static str]) -> Vec<&'static str> {
    let item = |p: &str| MenuItem { path: p.split(" > ").map(str::to_owned).collect(), leads: false };
    let through =
        |p: &&str| runs(Kind::Ordinary, &Caller::default(), Action::Menu(item(p)), &view(vec![], None));
    paths.iter().copied().filter(through).collect()
}
fn none(let_through: &[&str]) {
    assert!(let_through.is_empty(), "ran unasked: {let_through:?}");
}
fn desk(widgets: Vec<Widget>) -> Desk {
    let mut all = vec![w(Role::Window, "App")];
    all.extend(widgets);
    Desk::new(vec![FakeApp::new(1, "App", all)])
}
fn did(what: &str) -> Vec<Does> {
    vec![Does::Record(what.into())]
}
/// Says yes, after doing something to the desktop.
struct Meanwhile<F: Fn(&mut World) + Sync>(Arc<Fake>, F);
impl<F: Fn(&mut World) + Sync> Ask for Meanwhile<F> {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        (self.1)(&mut self.0.world());
        self.0.pass(Duration::from_millis(10));
        common::only_this(question)
    }
}
fn while_asked(desk: &Desk, steps: &Value, change: impl Fn(&mut World) + Sync) {
    let person = Meanwhile(desk.fake.clone(), change);
    let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
    let _ = desk.engine.act(&call, "App", steps);
}
