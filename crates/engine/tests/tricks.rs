//! Ways past the guard that need time, a second window or a job. An outside reviewer found them; each is
//! kept here so that it stays shut.
// The clock is for how long judging takes.
#![allow(clippy::unwrap_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::Desk;
use engine::guard::{Ask, Case, Guard, Question, Said, Verdict};
use engine::receipt::Receipt;
use engine::risk::Risk;
use engine::rules::{Caller, Level, What};
use engine::{Call, Outcome};
use hands::fake::{Does, Fake, FakeApp, Mischief, Twist, w};
use hands::{Action, App, Chord, Control, Id, Kind, MenuItem, Moment, Place, Role, View};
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
    Guard::default().judge(&common::table(caller), case, None)
}

fn question(verdict: Verdict) -> Question {
    match verdict {
        Verdict::Ask(q) => *q,
        other => panic!("it doesn't ask: {other:?}"),
    }
}

/// Says yes, after something happened in the meantime.
struct Meanwhile(Arc<Fake>, Vec<Does>, AtomicBool);

impl Ask for Meanwhile {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        if !self.2.swap(true, Ordering::SeqCst) {
            self.1.iter().for_each(|d| self.0.world().by_itself(1, Duration::ZERO, d.clone()));
            self.0.pass(Duration::from_millis(10));
        }
        common::only_this(question)
    }
}

fn while_asked(app: FakeApp, meanwhile: Vec<Does>, target: &str) -> (Outcome, Vec<String>) {
    let name = app.app.name.clone();
    let desk = Desk::new(vec![app]);
    let person = Meanwhile(desk.fake.clone(), meanwhile, AtomicBool::new(false));
    let call = Call { caller: common::here(), person: &person, cancelled: &|| false };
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
        assert!(matches!(out.receipts[..], [Receipt::Refused(_)]) && record.is_empty(), "{}", out.text);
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
    let sort = Control {
        place: Place::page("https://example.com/", None),
        ..control(2, Role::MenuButton, "Delete account", 1)
    };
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
    let full = Caller::at(Level::Full);
    assert!(matches!(judge(Kind::Ordinary, &full, paste, vec![secret], Some(2)), Verdict::Never(_)));
}

#[test]
fn a_job_covers_every_risk_in_a_name_or_none() {
    let caller = common::may("test.app", &[What::Send]);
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
    let space = Action::Keys(Chord::parse("space").unwrap(), None);
    let verdict = judge(Kind::Ordinary, &Caller::default(), space, window.clone(), Some(77));
    assert!(matches!(verdict, Verdict::Never(_)), "it could be typed into a password");
    for key in ["return", "down"] {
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
    assert_eq!(press(&long), "click “Delete everything⏎now”");
    // A long one is shortened, and says so. What it costs is told all the same.
    let what = press(&format!("Delete {} and pay $900", "x".repeat(900)));
    assert!(what.starts_with("click “Delete xxx") && what.ends_with("x…” (shortened), for $900"), "{what}");
    // The plainest sentence, and that there is more.
    let text = |id, s: &str| Control { value: s.into(), ..control(id, Role::Text, "", 1) };
    let ok = control(4, Role::Button, "OK", 1);
    let all = vec![text(2, "Please read carefully."), text(3, "This will delete everything."), ok.clone()];
    let what = ask(Kind::Ordinary, Action::Press(ok), all, None);
    assert!(
        what.contains("This will delete everything.") && what.contains("Please read carefully."),
        "{what}"
    );
    // Where an address really leads, and what Return would send.
    let enter = |kind, page, value: &str| {
        let c = Control { place: page, value: value.into(), ..control(2, Role::Field, "Message Ana", 1) };
        let keys = Action::Keys(Chord::parse("return").unwrap(), Some(c.clone()));
        ask(kind, keys, vec![c], Some(2))
    };
    let what = enter(Kind::Browser, Place::App, "https://bank.example.com:aaaa@evil.example.com/x");
    assert!(what.starts_with("open and use evil.example.com,"), "{what}");
    let what = enter(Kind::Messenger, Place::App, "see you at 5");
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

/// What the guard says of a press and of whatever else comes to the same.
fn risk_of(kind: Kind, action: Action, controls: Vec<Control>, focus: Option<u64>) -> Option<Risk> {
    match judge(kind, &Caller::default(), action, controls, focus) {
        Verdict::Ask(q) => Some(q.risk),
        Verdict::Go(_) => None,
        Verdict::Never(why) => panic!("{why:?}"),
    }
}

#[test]
fn opening_is_judged_like_pressing() {
    for role in [Role::Radio, Role::Checkbox, Role::Switch, Role::Button, Role::Slider] {
        let c = control(2, role, "Anyone with the link", 1);
        assert_eq!(risk_of(Kind::Ordinary, Action::Open(c.clone()), vec![c], None), Some(Risk::Publish));
    }
}

#[test]
fn a_yes_is_not_for_other_words_beside_a_button_that_names_itself() {
    let window = || {
        let to = w(Role::Popup, "To").offers(&["Ana", "Everyone"]).holds("Ana");
        let delete = w(Role::Button, "Delete").does(did("deleted"));
        let text = w(Role::Text, "").holds("Delete draft.txt?");
        FakeApp::new(1, "Bills", vec![w(Role::Window, "Bills"), text, delete, to])
    };
    let (out, record) = while_asked(window(), vec![], "Delete");
    assert_eq!(record, ["deleted"], "{}", out.text);
    for meanwhile in [Does::Say(2, "Delete all 400 files?".into()), Does::Say(4, "Everyone".into())] {
        let (out, record) = while_asked(window(), vec![meanwhile], "Delete");
        assert!(matches!(out.receipts[..], [Receipt::Refused(_)]) && record.is_empty(), "{}", out.text);
    }
}

#[test]
fn the_question_names_the_site_a_browser_would_go_to() {
    for address in [
        "evil.example.com/?u=https://bank.example.com/",
        "https:evil.example.com",
        "HTTPS:\\\\evil.example.com\\@bank.example.com",
        "https://bank.example.com@evil.example.com#https://bank.example.com",
    ] {
        let c = Control { value: address.into(), ..control(2, Role::Field, "Address", 1) };
        let keys = Action::Keys(Chord::parse("return").unwrap(), Some(c.clone()));
        let what = question(judge(Kind::Browser, &Caller::default(), keys, vec![c], Some(2))).what;
        assert!(what.starts_with("open and use evil.example.com,"), "{address}: {what}");
    }
}

#[test]
fn return_in_a_search_field_still_presses_the_default_button() {
    let field = control(2, Role::Field, "Filter", 1);
    let all = control(3, Role::Button, "Delete all", 1);
    let view = View {
        controls: vec![field.clone(), all],
        focus: Some(Id(2)),
        default: Some(Id(3)),
        ..View::default()
    };
    let action = Action::Keys(Chord::parse("return").unwrap(), Some(field));
    let case = Case { app: app(Kind::Ordinary), action, view: &view, marked: false, now: Moment::default() };
    assert_eq!(
        question(Guard::default().judge(&common::table(&Caller::default()), case, None)).risk,
        Risk::Delete
    );
}

/// The person waits for this, and so does every other agent that wants the front.
#[test]
fn a_page_of_the_same_word_is_judged_at_once() {
    let ok = control(3, Role::Button, "OK", 1);
    let text = Control { value: "delete your data ".repeat(20_000), ..control(2, Role::Text, "", 1) };
    let began = std::time::Instant::now();
    assert_eq!(risk_of(Kind::Ordinary, Action::Press(ok.clone()), vec![text, ok], None), Some(Risk::Delete));
    assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
}

#[test]
fn a_button_in_a_page_that_calls_itself_a_popup_is_a_button() {
    for role in [Role::Popup, Role::MenuButton, Role::Combo] {
        let c = Control {
            place: Place::page("https://example.com/", None),
            ..control(2, role, "Delete account", 1)
        };
        for key in ["space", "return"].into_iter().filter(|_| role != Role::Combo) {
            let keys = Action::Keys(Chord::parse(key).unwrap(), Some(c.clone()));
            assert_eq!(
                risk_of(Kind::Browser, keys, vec![c.clone()], Some(2)),
                Some(Risk::Delete),
                "{role:?}"
            );
        }
        let warning = Control { value: "Delete your account?".into(), ..control(1, Role::Text, "", 1) };
        let vague = Control { label: "OK".into(), ..c.clone() };
        let shown = Action::Unfold(vague.clone());
        assert_eq!(risk_of(Kind::Browser, shown, vec![warning, vague], None), Some(Risk::Delete), "{role:?}");
        let nameless = Control { label: String::new(), ..c };
        let shown = Action::Unfold(nameless.clone());
        assert_eq!(risk_of(Kind::Browser, shown, vec![nameless], None), Some(Risk::Unclear), "{role:?}");
    }
}

#[test]
fn nothing_is_pasted_where_the_cursor_is_not_shown() {
    let full = Caller::at(Level::Full);
    let menu = |last: &str| Action::Menu(MenuItem { path: vec!["Edit".into(), last.into()], leads: false });
    let judged = |last: &str| judge(Kind::Ordinary, &full, menu(last), vec![], Some(77));
    assert!(matches!(judged("Paste"), Verdict::Never(_)) && matches!(judged("Einfügen"), Verdict::Never(_)));
    assert!(matches!(judged("Undo"), Verdict::Go(_)));
}

#[test]
fn every_key_that_moves_a_slider_is_judged_by_its_name() {
    let c = control(2, Role::Slider, "Slide to pay", 1);
    for key in ["right", "up", "end", "home", "pageup", "pagedown"] {
        let keys = Action::Keys(Chord::parse(key).unwrap(), Some(c.clone()));
        assert_eq!(risk_of(Kind::Ordinary, keys, vec![c.clone()], Some(2)), Some(Risk::Pay), "{key}");
    }
}

#[test]
fn a_menu_that_only_shows_does_not_excuse_an_item_that_acts() {
    for path in [["Table", "Columns", "Delete"], ["Sort By", "More", "Delete"]] {
        let item = MenuItem { path: path.map(str::to_owned).to_vec(), leads: false };
        assert_eq!(risk_of(Kind::Ordinary, Action::Menu(item), vec![], None), Some(Risk::Delete), "{path:?}");
    }
}

#[test]
fn what_the_agent_itself_calls_risky_is_not_covered_by_a_job() {
    let caller = common::may("test.app", &[What::Send]);
    let c = control(2, Role::Button, "Send", 1);
    let view = View { controls: vec![c.clone()], ..View::default() };
    let case = Case {
        app: app(Kind::Ordinary),
        action: Action::Press(c),
        view: &view,
        marked: true,
        now: Moment::default(),
    };
    assert_eq!(question(Guard::default().judge(&common::table(&caller), case, None)).risk, Risk::Send);
}

/// An app that hangs in front, or is slow to come there, doesn't keep the front.
#[test]
fn an_app_that_hangs_in_front_gives_it_back() {
    let troubles =
        [vec![Mischief::Act(2, Twist::Hang { happens: false })], vec![Mischief::Sluggish(1_500)], vec![]];
    for trouble in troubles {
        let save = w(Role::Button, "Save").does(did("saved"));
        let mut app = FakeApp::new(1, "App", vec![w(Role::Window, "App"), save]);
        app.widgets[1].shy = true;
        let desk = Desk::new(vec![app]);
        // The first try is from behind. In front it takes a few until the app notices where it is.
        for n in 2..12 {
            trouble.iter().for_each(|t| {
                desk.fake.world().suffer(
                    1,
                    &match t {
                        Mischief::Act(_, twist) => Mischief::Act(n, twist.clone()),
                        other => other.clone(),
                    },
                );
            });
        }
        let out = desk.does(&[("click", "Save", "")]);
        assert_eq!(desk.fake.world().front, Some(99));
        assert!(!out.borrowed.is_empty());
        for b in &out.borrowed {
            assert!(b.took <= Duration::from_millis(250), "{trouble:?} kept it {:?}", b.took);
        }
    }
}
