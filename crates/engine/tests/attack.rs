//! Ways past the guard, found by a hostile reviewer. Each test says what should happen, so one that
//! fails is a way past that is open. Tests under `held` are attacks that didn't work.
#![allow(clippy::unwrap_used, clippy::panic, clippy::expect_used)]

#[path = "attack/again.rs"]
mod again;
mod common;
#[path = "attack/ordinary.rs"]
mod ordinary;
#[path = "attack/others.rs"]
mod others;
#[path = "attack/runs.rs"]
mod runs;
#[path = "attack/secret.rs"]
mod secret;
#[path = "attack/third.rs"]
mod third;
#[path = "attack/yes.rs"]
mod yes;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::Desk;
use engine::Call;
use engine::guard::{Ask, Case, Guard, Question, Said, Verdict};
use engine::receipt::Receipt;
use engine::risk::Risk;
use engine::rules::{Answer, Caller, Level, Rule, What, Where};
use hands::fake::{Does, Fake, FakeApp, Mischief, World, w};
use hands::{Action, App, Chord, Control, Id, Kind, MenuItem, Moment, Place, Role, View};
use serde_json::{Value, json};

// ---- helpers ----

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
fn page(control: Control) -> Control {
    Control { place: web(true), ..control }
}
fn window() -> Control {
    Control { depth: 0, ..c(1, Role::Window, "App") }
}
fn full() -> Caller {
    Caller::at(Level::Full)
}
fn with_job(risks: &[Risk]) -> Caller {
    let what = |risk: &Risk| match risk {
        Risk::Send => What::Send,
        Risk::Delete => What::Delete,
        Risk::Pay => What::Pay,
        Risk::Publish => What::Publish,
        other => panic!("{other:?}"),
    };
    common::may("test.app", &risks.iter().map(what).collect::<Vec<_>>())
}
/// The window, with what else is known of it.
fn view(controls: Vec<Control>, focus: Option<u64>, default: Option<u64>) -> View {
    let mut all = vec![window()];
    all.extend(controls);
    View { controls: all, focus: focus.map(Id), default: default.map(Id), ..View::default() }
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
fn question(verdict: Verdict) -> Question {
    match verdict {
        Verdict::Ask(q) => *q,
        other => panic!("it doesn't ask: {other:?}"),
    }
}
fn keys(chord: &str, at: &Control) -> Action {
    Action::Keys(Chord::parse(chord).unwrap(), Some(at.clone()))
}
fn menu(path: &str) -> Action {
    Action::Menu(MenuItem { path: path.split(" > ").map(str::to_owned).collect(), leads: false })
}
/// Labels that a click runs without a question, in a window that says this.
fn clicked(says: &[&str], labels: &[&str]) -> Vec<String> {
    let through = |label: &&&str| {
        let button = c(2, Role::Button, label);
        let mut all: Vec<Control> = (10..).zip(says).map(|(i, s)| text(i, s)).collect();
        all.push(button.clone());
        runs(Kind::Ordinary, &Caller::default(), Action::Press(button), &view(all, None, None))
    };
    labels.iter().filter(through).map(|l| (*l).to_owned()).collect()
}
fn did(what: &str) -> Vec<Does> {
    vec![Does::Record(what.into())]
}
fn desk(widgets: Vec<hands::fake::Widget>) -> Desk {
    let mut all = vec![w(Role::Window, "App")];
    all.extend(widgets);
    Desk::new(vec![FakeApp::new(1, "App", all)])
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
fn while_asked(desk: &Desk, steps: &Value, change: impl Fn(&mut World) + Sync) -> engine::Outcome {
    let person = Meanwhile(desk.fake.clone(), change);
    let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
    desk.engine.act(&call, "App", steps)
}
fn click(target: &str) -> Value {
    json!([{"do": "click", "target": target}])
}
