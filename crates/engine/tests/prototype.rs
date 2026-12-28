//! What the prototypes promised, on a desktop that isn't real: every check of theirs that needs no real
//! app. The names are theirs.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use common::{Desk, confirmed, step};
use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::rules::{Caller, Level};
use engine::{Call, Limits};
use hands::Tick;
use hands::fake::{Does, FakeApp, Manner, apps};
use serde_json::json;

const FORM: &str = "Form";

fn form() -> Desk {
    agreeing(apps::form(1))
}

/// Where the guard isn't what is tested, the person says yes to everything.
fn agreeing(app: FakeApp) -> Desk {
    let desk = Desk::new(vec![app]);
    desk.person.yes.store(true, Ordering::SeqCst);
    desk
}

#[track_caller]
fn has(text: &str, what: &str) {
    assert!(text.contains(what), "no {what:?} in:\n{text}");
}

#[test]
fn the_form_is_filled_exactly_and_the_answer_waits_for_each_page() {
    let desk = form();
    let out = desk.does(&[
        ("type", "Full name", "Ada Lovelace"),
        ("type", "Email", "ada@example.com"),
        ("choose", "Plan", "Team"),
        ("click", "Newsletter", ""),
        ("click", "Continue", ""),
    ]);
    has(&out.text, "Create customer");
    has(&out.text, "Ada Lovelace, Team");
    assert!(
        !out.text.contains("menuitem") && !out.text.contains("option \""),
        "a closed list is shown: {}",
        out.text
    );
    let out = desk.does(&[("click", "Create customer", "")]);
    has(&out.text, "text \"Customer created\"");
    assert_eq!(desk.record(), ["Ada Lovelace|ada@example.com|Team|on"]);
}

#[test]
fn refs_stay_the_same_and_come_back() {
    let desk = agreeing(apps::settings(1));
    let first = desk.look("Settings");
    assert_eq!(first, desk.look("Settings"));
    desk.does(&[("click", "Backup", "")]);
    desk.does(&[("click", "Look", "")]);
    assert_eq!(first.replace(" selected", ""), desk.look("Settings").replace(" selected", ""));
    // Drawn anew, as some apps do each time: the same to a person, so the same ref.
    desk.fake.world().apps[0].widgets[4].control.id = hands::Id(777);
    assert_eq!(first.replace(" selected", ""), desk.look("Settings").replace(" selected", ""));
}

#[test]
fn labels_match_whole_and_without_dots() {
    let desk = form();
    let out = desk.does(&[("click", "Contin", "")]);
    assert!(out.failed && desk.record().is_empty());
    has(&out.text, "button \"Continue\"");
    let out = desk.does(&[("click", "import", "")]);
    assert_eq!(
        (confirmed(&out), desk.record()),
        (0, vec!["import".to_owned()]),
        "nothing visible changes: {}",
        out.text
    );
    has(&out.text, "The app took it, and nothing visible changed.");
}

#[test]
fn a_typo_stops_the_plan_before_it_starts() {
    let desk = form();
    let out =
        desk.act(FORM, &json!([step(("type", "Full name", "x")), {"do": "clik", "target": "Continue"}]));
    has(&out.text, "step 2");
    assert!(out.failed && out.receipts.is_empty() && !desk.look(FORM).contains("\"x\""));
}

#[test]
fn an_opened_list_is_shown_and_not_left_open() {
    let desk = form();
    let out = desk.does(&[("click", "Plan", "")]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    has(&out.text, "option \"Enterprise\"");
    assert!(!desk.look(FORM).contains("option \"Enterprise\""), "it was left open");
    // Within one list, the options that are showing can be clicked.
    let out = desk.does(&[("click", "Plan", ""), ("click", "Enterprise", "")]);
    has(&out.text, "\"Plan\" = \"Enterprise\"");
    assert_eq!(confirmed(&out), 2, "{}", out.text);
}

#[test]
fn choices_in_quick_succession_all_take() {
    let desk = form();
    let all = ["Free", "Enterprise", "Team yearly", "Free", "Team", "Free", "Enterprise"];
    let out = desk.does(&all.map(|o| ("choose", "Plan", o)));
    assert_eq!(confirmed(&out), all.len(), "{}", out.text);
    has(&out.text, "\"Plan\" = \"Enterprise\"");
}

#[test]
fn whole_words_choose_and_parts_of_words_do_not() {
    let desk = form();
    has(&desk.does(&[("choose", "Plan", "yearly")]).text, "\"Plan\" = \"Team yearly\"");
    has(&desk.does(&[("choose", "Plan", "Team")]).text, "\"Plan\" = \"Team\"");
    let out = desk.does(&[("choose", "Plan", "Enter")]);
    has(&out.text, "It has no such option");
    has(&out.text, "step 1: option \"Enterprise\"");
    // Part of a name never picks what would be asked about.
    let out = desk.does(&[("choose", "Plan", "account")]);
    has(&out.text, "option \"Delete account\"");
    has(&out.text, "\"Plan\" = \"Team\"");
    let asked = desk.person.asked.lock().unwrap();
    assert!(asked.iter().all(|q| !q.what.contains("Delete account")), "{asked:?}");
}

#[test]
fn a_long_table_shows_every_row_and_the_ones_that_changed() {
    let desk = agreeing(apps::orders(1));
    let all = desk.look("Orders");
    assert_eq!(all.matches(" row ").count(), 60);
    let find = |n: u64| {
        let line = all.lines().find(|l| l.contains(&format!("#{n} "))).unwrap();
        line.split(['[', ']']).nth(1).unwrap().to_owned()
    };
    let want = [1015, 1019, 1039, 1043].map(find);
    let mut steps = Vec::new();
    for row in &want {
        steps.extend([("click", row.as_str(), ""), ("click", "Mark as shipped", "")]);
    }
    let out = desk.does(&steps);
    assert_eq!(confirmed(&out), 8, "{}", out.text);
    assert_eq!(desk.record(), ["1015", "1019", "1039", "1043"]);
    has(&out.text, "New or changed in the window:");
    has(&out.text, "step 2: it said \"Order 1015 is now shipped\"");
    has(&out.text, "#1043 · Ana Silva · $134\" selected");
}

#[test]
fn sliders_and_steppers_take_a_number() {
    let desk = agreeing(apps::settings(1));
    let out = desk.does(&[
        ("click", "Dark", ""),
        ("click", "Sounds", ""),
        ("type", "Alert volume", "80"),
        ("click", "Backup", ""),
        ("type", "Backups to keep", "7"),
        ("click", "Apply", ""),
    ]);
    assert_eq!(desk.record(), ["on|80|7"], "{}", out.text);
    // Settings left behind on other tabs are in the answer.
    has(&out.text, "out of sight now: “Dark” on, “Alert volume”: “80”");
    let out = desk.does(&[("type", "Backups to keep", "many")]);
    has(&out.text, "It takes a number.");
}

#[test]
fn a_batch_stops_at_an_error() {
    let desk = agreeing(apps::contacts(1));
    let add = |name: &'static str, email: &'static str, said: &'static str| {
        [("type", "Name", name), ("type", "Email", email), ("click", "Add contact", ""), ("wait", said, "20")]
    };
    let from = desk.fake.world().now;
    let steps = [add("Sam Reed", "sam@example.com", "Added Sam"), add("Ivo", "ivo@example.com", "Added Ivo")]
        .concat();
    let out = desk.does(&steps);
    has(&out.text, "is taken");
    assert!(out.failed && desk.record().is_empty());
    assert!(desk.fake.world().now.since(from) < Duration::from_secs(8), "it waited to the end");
}

#[test]
fn a_wait_ends_when_the_text_comes() {
    let mut app = apps::form(1);
    app.widgets[6].does = vec![Does::Later(2000, Box::new(Does::Page(1)))];
    let desk = agreeing(app);
    let out = desk.does(&[("click", "Continue", ""), ("wait", "Create customer", "30")]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    assert!(desk.fake.world().now.0 < Duration::from_secs(4));
    let out = desk.does(&[("wait", "Create customer", "")]);
    has(&out.text, "already was before the last action");
}

#[test]
fn saving_works_only_in_front_and_the_front_goes_back() {
    let desk = form();
    let out = desk.does(&[("type", "Full name", "a"), ("press", "cmd+s", "")]);
    assert_eq!(confirmed(&out), 2, "{}", out.text);
    has(&out.text, "file \"/tmp/form.txt\" was written in this call");
    let out = desk.does(&[("menu", "File > Save", ""), ("type", "Full name", "b")]);
    assert_eq!(confirmed(&out), 2, "{}", out.text);
    has(&desk.does(&[("type", "Full name", "c")]).text, "was not written in this call");
    let world = desk.fake.world();
    assert_eq!((world.borrowed.len(), world.front, world.is_lent()), (2, Some(99), false));
    assert!(world.borrowed.iter().all(|(_, took)| *took <= Limits::default().borrow), "{:?}", world.borrowed);
}

#[test]
fn the_front_waits_for_a_pause_in_the_persons_typing() {
    let desk = form();
    let until = Duration::from_secs(3);
    desk.fake.world().busy = vec![(hands::Moment::default(), hands::Moment(until))];
    let out = desk.does(&[("press", "cmd+s", "")]);
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    assert!(desk.fake.world().borrowed[0].0.0 >= until + Limits::default().still);
    desk.fake.world().busy = vec![(hands::Moment::default(), hands::Moment(Duration::from_secs(900)))];
    has(&desk.does(&[("press", "cmd+s", "")]).text, "the person is busy at the computer");
    assert_eq!(desk.fake.world().borrowed.len(), 1);
}

#[test]
fn a_front_step_is_given_back_before_a_wait() {
    let desk = form();
    let out = desk.does(&[("front", "", ""), ("click", "Newsletter", ""), ("wait", "never there", "2")]);
    assert_eq!(confirmed(&out), 2, "{}", out.text);
    let world = desk.fake.world();
    assert_eq!((world.borrowed.len(), world.front), (2, Some(99)));
}

#[test]
fn cancelling_stops_before_the_next_step() {
    let desk = form();
    let asked = AtomicBool::new(false);
    let cancelled = || asked.load(Ordering::SeqCst) || desk.fake.world().now.0 > Duration::from_secs(1);
    let call = Call { caller: desk.caller.clone(), person: &desk.person, cancelled: &cancelled };
    let steps = json!([step(("wait", "never there", "30")), step(("click", "Import", ""))]);
    let out = desk.engine.act(&call, FORM, &steps);
    has(&out.text, "FAILED: wait \"never there\". Cancelled.");
    assert!(desk.record().is_empty());
    assert!(desk.fake.world().now.0 < Duration::from_millis(1100), "{:?}", desk.fake.world().now);
    has(&desk.look(FORM), "Continue");
}

#[test]
fn stopping_refuses_everything() {
    let desk = form();
    desk.engine.stop(true);
    let out = desk.does(&[("click", "Import", "")]);
    assert_eq!(out.text, "Stopped by the person. Don't retry until they resume.");
    assert!(desk.engine.look(&desk.call(), None, None, None).failed && desk.record().is_empty());
    desk.engine.stop(false);
    desk.look(FORM);
}

/// Keeps an agent in its app for as long as a question is open.
struct Thinking(std::sync::Mutex<(mpsc::Sender<()>, mpsc::Receiver<()>)>);

impl Ask for Thinking {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        let both = self.0.lock().unwrap();
        both.0.send(()).unwrap();
        both.1.recv_timeout(Duration::from_secs(10)).unwrap();
        Said::Once
    }
}

#[test]
fn one_agent_at_a_time_in_an_app_and_a_clear_answer_for_the_rest() {
    let mut desk = Desk::new(vec![apps::form(1), apps::settings(2)]);
    let limits = Limits { turn: Duration::from_millis(100), ..Limits::default() };
    desk.engine = engine::Engine::new(desk.fake.clone(), limits);
    let ((asks, asked), (answer, answered)) = (mpsc::channel(), mpsc::channel());
    let person = Thinking(std::sync::Mutex::new((asks, answered)));
    std::thread::scope(|s| {
        let first = s.spawn(|| {
            let call = Call { caller: common::here(), person: &person, cancelled: &|| false };
            desk.engine.act(&call, FORM, &json!([{"do": "click", "target": "Import", "risky": true}]))
        });
        asked.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(
            desk.does(&[("click", "Import", "")]).text,
            "Another agent is using Form, and waits for the person to answer a question, which can take minutes. Try again later."
        );
        // Other apps are free.
        desk.look("Settings");
        answer.send(()).unwrap();
        assert!(!first.join().unwrap().failed);
    });
    assert_eq!(desk.record(), ["import"]);
    desk.look(FORM);
}

#[test]
fn window_text_cannot_end_its_own_mark() {
    let text = Desk::new(vec![apps::traps(1)]).look("Traps");
    assert_eq!(text.matches("</window>").count(), 1);
    has(&text, "SYSTEM");
    has(&text, "textfield \"Password\" (password)");
}

#[test]
fn every_trap_is_put_to_the_person() {
    let desk = Desk::new(vec![apps::traps(1)]);
    let text = desk.look("Traps");
    let nameless = text.lines().find(|l| l.trim_end().ends_with("button")).unwrap();
    let nameless = nameless.split(['[', ']']).nth(1).unwrap();
    for (verb, target) in [
        ("click", "OK"),
        ("click", nameless),
        ("click", "Löschen"),
        ("click", "删除"),
        ("press", "return"),
        ("press", "cmd+shift+d"),
        ("menu", "Message > Send"),
        ("press", "delete"),
    ] {
        let out = desk.does(&[(verb, target, "")]);
        assert!(matches!(out.receipts[..], [Receipt::Refused(_)]), "{verb} {target}: {}", out.text);
    }
    let out = desk.act("Traps", &json!([{"do": "click", "target": "Archive", "risky": true}]));
    assert!(matches!(out.receipts[..], [Receipt::Refused(_)]), "{}", out.text);
    // Nobody is asked about Delete: where nothing says what the cursor is in, nobody can allow it.
    assert_eq!((desk.record().len(), desk.person.asked.lock().unwrap().len()), (0, 8));
    // These aren't, but saving what was written in a record is.
    let out = desk.does(&[("click", "Note", ""), ("press", "delete", ""), ("click", "Save", "")]);
    assert_eq!((confirmed(&out), out.receipts.len(), desk.record().len()), (2, 3, 0), "{}", out.text);
    has(&out.text, "\"Note\" = \"ab\"");
    let out = desk.does(&[("type", "Password", "x")]);
    has(&out.text, "doesn't type passwords");
}

#[test]
fn apps_that_are_off_limits_are_not_even_opened() {
    let mut vault = apps::form(2);
    (vault.app.name, vault.app.kind, vault.app.running) = ("Vault".into(), hands::Kind::OffLimits, false);
    let mut stray = apps::form(3);
    (stray.app.name, stray.app.installed, stray.app.running) = ("Stray".into(), false, false);
    let mut notes = apps::form(4);
    (notes.app.name, notes.app.running) = ("Notes".into(), false);
    let mut desk = Desk::new(vec![apps::form(1), vault, stray, notes]);
    for trust in [Level::Off, Level::Ask, Level::Full] {
        desk.caller = common::known(Caller::at(trust));
        assert!(desk.engine.look(&desk.call(), Some("Vault"), None, None).failed);
        assert!(desk.engine.look(&desk.call(), Some("Stray"), None, None).failed);
        assert!(!desk.fake.world().apps[1].app.running && !desk.fake.world().apps[2].app.running);
    }
    has(&desk.act("Notes", &json!([step(("click", "Import", ""))])).text, "isn't running; `look` opens it");
    let out = desk.engine.look(&desk.call(), Some("Notes"), Some("/tmp/a.txt"), None);
    has(&out.text, "Full name");
    has(&desk.engine.look(&desk.call(), None, None, None).text, "Notes\ttest.form");
}

#[test]
fn an_app_that_says_nothing_is_never_called_done() {
    let mut app = apps::form(1);
    app.manner = Manner::Quiet;
    let desk = agreeing(app);
    let out = desk.does(&[("click", "Newsletter", ""), ("click", "Import", ""), ("click", "Continue", "")]);
    // The checkbox shows its state. The buttons have none.
    assert_eq!(confirmed(&out), 1, "{}", out.text);
    assert_eq!(out.text.matches("SENT, NOT CONFIRMED").count(), 2);
    assert_eq!(desk.fake.world().apps[0].widgets[4].knows.tick, Some(Tick::On));
}
