//! Ways past the guard that need time, a second window or a job. An outside reviewer found them; each is
//! kept here so that it stays shut.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::Desk;
use engine::guard::{Ask, Caller, Case, Guard, Question, Trust, Verdict};
use engine::job::Job;
use engine::receipt::Receipt;
use engine::risk::Risk;
use engine::{Call, Outcome};
use hands::fake::{Does, Fake, FakeApp, Mischief, w};
use hands::{Action, App, Chord, Control, Id, Kind, MenuItem, Moment, Role, View};
use serde_json::json;

fn app(kind: Kind) -> App {
    App { run: 1, name: "App".into(), key: "test.app".into(), kind, running: true, installed: true }
}

fn control(id: u64, role: Role, label: &str, depth: u8) -> Control {
    Control { id: Id(id), role, label: label.into(), depth, ..Control::default() }
}

/// What the guard says of an action in a window, to an agent at Ask or with a job.
fn judge(kind: Kind, caller: &Caller, action: Action, controls: Vec<Control>, focus: Option<u64>) -> Verdict {
    let view = View { controls, focus: focus.map(Id), ..View::default() };
    let case = Case { app: app(kind), action, view: &view, marked: false, now: Moment::default() };
    Guard::default().judge(caller, case, None)
}

fn question(verdict: Verdict) -> Question {
    match verdict {
        Verdict::Ask(q) => q,
        other => panic!("it doesn't ask: {other:?}"),
    }
}

/// Says yes, after something happened in the meantime.
struct Meanwhile(Arc<Fake>, Vec<Does>, AtomicBool);

impl Ask for Meanwhile {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> bool {
        if !self.2.swap(true, Ordering::SeqCst) {
            self.1.iter().for_each(|d| self.0.world().by_itself(1, Duration::ZERO, d.clone()));
            self.0.pass(Duration::from_millis(10));
        }
        true
    }
}

fn while_asked(app: FakeApp, meanwhile: Vec<Does>, target: &str) -> (Outcome, Vec<String>) {
    let name = app.app.name.clone();
    let desk = Desk::new(vec![app]);
    let person = Meanwhile(desk.fake.clone(), meanwhile, AtomicBool::new(false));
    let call = Call { caller: Caller::default(), person: &person, cancelled: &|| false };
    let out = desk.engine.act(&call, &name, &json!([{"do": "click", "target": target}]));
    (out, desk.record())
}

fn did(what: &str) -> Vec<Does> {
    vec![Does::Record(what.into())]
}

#[test]
fn a_yes_is_not_for_another_control_or_other_words_in_a_field() {
    let list = || {
        let a = w(Role::Button, "Delete").does(did("A"));
        let b = w(Role::Button, "Delete").does(did("B")).hidden();
        FakeApp::new(1, "Bills", vec![w(Role::Window, "Bills"), a, b, w(Role::Area, "Note").holds("a")])
    };
    let (out, record) = while_asked(list(), vec![], "Delete");
    assert_eq!(record, ["A"], "{}", out.text);
    for meanwhile in [vec![Does::Show(2, false), Does::Show(3, true)], vec![Does::Say(4, "b".into())]] {
        let (out, record) = while_asked(list(), meanwhile, "Delete");
        assert!(matches!(out.receipts[..], [Receipt::Failed(_)]) && record.is_empty(), "{}", out.text);
    }
}

#[test]
fn what_waits_for_the_front_is_judged_again() {
    let ok = w(Role::Button, "OK").does(did("ok"));
    let mut app = FakeApp::new(1, "App", vec![w(Role::Window, "App"), w(Role::Text, "Preferences"), ok]);
    app.widgets[2].shy = true;
    let desk = Desk::new(vec![app]);
    {
        let mut world = desk.fake.world();
        world.suffer(1, &Mischief::Busy(0, 4_000));
        world.suffer(1, &Mischief::Itself(2_000, Does::Say(2, "Delete your account?".into())));
    }
    let out = desk.does(&[("click", "OK", "")]);
    assert!(matches!(out.receipts[..], [Receipt::Refused(_)]), "{}", out.text);
    assert!(desk.record().is_empty() && desk.person.asked.lock().unwrap().len() == 1);
}

#[test]
fn a_file_is_opened_by_leave_only_and_an_address_never() {
    let desk = Desk::new(vec![hands::fake::apps::form(1)]);
    let open = |file: &str| desk.engine.look(&desk.call(), Some("Form"), Some(file), None);
    assert!(open("/tmp/a.docm").failed && desk.fake.world().apps[0].files.is_empty());
    assert_eq!(desk.person.asked.lock().unwrap()[0].risk, Risk::Open);
    desk.person.yes.store(true, Ordering::SeqCst);
    assert!(open("https://example.com/?q=secret").text.contains("full path"));
    assert!(!open("/tmp/a.txt").failed && desk.fake.world().apps[0].files.len() == 1);
}

#[test]
fn a_button_belongs_to_the_window_around_it() {
    let said = Control { value: "All your files will be deleted.".into(), ..control(2, Role::Text, "", 1) };
    let ok = control(5, Role::Button, "OK", 1);
    let window = |title: &str| {
        let hi = Control { value: "hi".into(), ..control(4, Role::Text, "", 2) };
        vec![
            control(1, Role::Window, title, 0),
            said.clone(),
            control(3, Role::Dialog, "", 1),
            hi,
            ok.clone(),
        ]
    };
    let mut two = vec![control(7, Role::Window, "First", 0), control(8, Role::Button, "Save", 1)];
    two.extend(window("Second"));
    let asked = question(judge(Kind::Ordinary, &Caller::default(), Action::Press(ok.clone()), two, None));
    assert_eq!((asked.risk, asked.window.as_str()), (Risk::Delete, "Second"));
}

#[test]
fn a_page_cannot_hide_a_button_in_a_list() {
    let sort = Control { page: true, ..control(2, Role::MenuButton, "Delete account", 1) };
    let verdict = judge(Kind::Browser, &Caller::default(), Action::Unfold(sort.clone()), vec![sort], None);
    assert_eq!(question(verdict).risk, Risk::Delete);
    let share = control(3, Role::MenuButton, "Share", 1);
    let mail = Control { of: Some(Id(3)), ..control(4, Role::Option, "Mail", 2) };
    let pick = Action::Pick { of: share.clone(), option: mail.clone() };
    let verdict = judge(Kind::Ordinary, &Caller::default(), pick, vec![share, mail], None);
    assert!(matches!(verdict, Verdict::Ask(_)));
}

#[test]
fn nothing_is_pasted_into_a_password_field() {
    let secret = Control { secure: true, ..control(2, Role::Field, "Password", 1) };
    let paste = Action::Menu(MenuItem { path: vec!["Edit".into(), "Paste".into()], leads: false });
    let full = Caller { trust: Trust::Full, ..Caller::default() };
    assert!(matches!(judge(Kind::Ordinary, &full, paste, vec![secret], Some(2)), Verdict::Never(_)));
}

#[test]
fn a_job_covers_every_risk_in_a_name_or_none() {
    let job = Job::new("Mail", &["test.app"], &[Risk::Send], Moment(Duration::from_secs(9)), 9);
    let caller = Caller { job: Some(job), ..Caller::default() };
    let press = |label: &str| {
        let c = control(2, Role::Button, label, 1);
        judge(Kind::Ordinary, &caller, Action::Press(c.clone()), vec![c], None)
    };
    assert!(matches!(press("Send"), Verdict::Go(_)));
    for more in ["Send money", "Submit order", "Share publicly", "Send and delete conversation", "Send $20"] {
        assert!(matches!(press(more), Verdict::Ask(_)), "{more}");
    }
}

#[test]
fn keys_for_something_unseen_are_not_ordinary() {
    let window = vec![control(1, Role::Window, "App", 0)];
    for key in ["space", "return", "down"] {
        let keys = Action::Keys(Chord::parse(key).unwrap(), None);
        let verdict = judge(Kind::Ordinary, &Caller::default(), keys, window.clone(), Some(77));
        assert_eq!(question(verdict).risk, Risk::Unclear, "{key}");
    }
}

#[test]
fn the_question_shows_what_will_happen() {
    let ask = |kind, action, controls, focus| {
        question(judge(kind, &Caller::default(), action, controls, focus)).what
    };
    let press = |label: &str| {
        let c = control(2, Role::Button, label, 1);
        ask(Kind::Ordinary, Action::Press(c.clone()), vec![c], None)
    };
    // Nothing unseen, nothing turned around, no second line, and the end of a long name too.
    let long = format!("Delete {}{}", "\u{200b}".repeat(300), "everything\u{202e}\nnow");
    assert_eq!(press(&long), "“Delete everything⏎now”");
    assert!(press(&format!("Delete {} and pay $900", "x".repeat(900))).ends_with("and pay $900”"));
    // The plainest sentence, and that there is more.
    let text = |id, s: &str| Control { value: s.into(), ..control(id, Role::Text, "", 1) };
    let ok = control(4, Role::Button, "OK", 1);
    let all = vec![text(2, "Please read carefully."), text(3, "This will delete everything."), ok.clone()];
    let what = ask(Kind::Ordinary, Action::Press(ok), all, None);
    assert!(what.contains("This will delete everything.") && what.contains("1 more"), "{what}");
    // Where an address really leads, and what Return would send.
    let enter = |kind, page, value: &str| {
        let c = Control { page, value: value.into(), ..control(2, Role::Field, "Message Ana", 1) };
        let keys = Action::Keys(Chord::parse("return").unwrap(), Some(c.clone()));
        ask(kind, keys, vec![c], Some(2))
    };
    let what = enter(Kind::Browser, false, "https://bank.example.com:aaaa@evil.example.com/x");
    assert!(what.starts_with("go to evil.example.com,"), "{what}");
    let what = enter(Kind::Messenger, false, "see you at 5");
    assert!(what.contains("Message Ana") && what.contains("see you at 5"), "{what}");
}

#[test]
fn a_line_break_does_not_send_a_message() {
    let desk = Desk::new(vec![hands::fake::apps::form(1)]);
    let out = desk.does(&[("type", "Full name", "hi\n")]);
    assert!(
        matches!(out.receipts[..], [Receipt::Failed(_)]) && out.text.contains("one line"),
        "{}",
        out.text
    );
}
