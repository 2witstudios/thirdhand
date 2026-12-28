//! The whole engine on a real Mac: looks, steps and their receipts, on the form behind someone else's app and in a Chrome
//! that has just started. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test engine -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;
mod named;
mod which;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits, Outcome};
use form::Form;
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use objc2_core_graphics::{
    CGEvent, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGWindowLevelKey,
};
use serde_json::{Value, json};

/// Nobody is there to answer. At Full only what always asks comes to them.
struct Nobody;

impl Ask for Nobody {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        Said::No
    }
}

fn call() -> Call<'static> {
    Call { caller: Caller::at(Level::Full), person: &Nobody, cancelled: &|| false }
}

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens windows and takes the front. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let folder = std::env::temp_dir().join(format!("thirdhand-engine-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let tests: [(&str, Test); 4] = [
            ("the form", works),
            ("a control has the name it says it has, or none", named::by_the_text_it_names),
            ("a list that comes late is shut, and the agent hears that it may", late),
            ("a Chrome just started", starts),
        ];
        let failed = tests.into_iter().filter(|(name, test)| {
            let ok = catch_unwind(AssertUnwindSafe(|| test(&folder))).is_ok();
            println!("{} {name}", if ok { "ok    " } else { "FAILED" });
            !ok
        });
        let failed = failed.count();
        let _ = std::fs::remove_dir_all(&folder);
        std::process::exit(i32::from(failed > 0));
    });
    front::turn(main);
}

fn text(out: &Outcome) -> String {
    out.text.lines().map(|l| format!("       {l}\n")).collect()
}

type Test = fn(&Path);

/// What a step has to end in.
#[derive(Clone, Copy, PartialEq, Debug)]
enum End {
    Confirmed,
    /// Done, and nothing has to have shown that it worked.
    Done,
}

/// Every kind of step, each in a call of its own, so that one that fails doesn't keep the others from being tried.
fn works(folder: &Path) {
    form::build(folder);
    let form = form::open(folder, 0);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let look = engine.look(&call(), Some("Contract"), None, None);
    println!("{}", text(&look));
    assert!(!look.failed && look.text.contains("Before") && !look.text.contains("hunter2"));
    // The step, how it ends, and what the form writes down of it. After typing and a press the hands can't say that the app
    // handled it, so the engine doesn't confirm those (docs/contract.md, section 2).
    let steps: [(Value, End, &str); 10] = [
        (json!({"do": "type", "target": "Name", "text": "Ada"}), End::Done, "Name=Ada"),
        (json!({"do": "click", "target": "News"}), End::Confirmed, "News=on"),
        (json!({"do": "choose", "target": "Plan", "text": "Team"}), End::Confirmed, "Plan=Team"),
        (json!({"do": "click", "target": "Go"}), End::Done, "Go"),
        (json!({"do": "wait", "target": "Went"}), End::Confirmed, "Go"),
        (json!({"do": "menu", "target": "File > Export > As text"}), End::Done, "Export"),
        // A sheet is a window in use and in another one too, and its button has one name all the same.
        (json!({"do": "menu", "target": "File > Ask"}), End::Done, "Ask"),
        (json!({"do": "click", "target": "Keep"}), End::Done, "Keep"),
        (json!({"do": "press", "target": "cmd+s"}), End::Done, "Save"),
        (json!({"do": "click", "target": "Move"}), End::Done, "Move"),
    ];
    let mut wrong = Vec::new();
    for (step, end, line) in steps {
        let from = clock::now();
        let out = engine.act(&call(), "Contract", &json!([step.clone()]));
        println!("       {step}: {:?}, {} lendings", clock::now().since(from), out.borrowed.len());
        println!("{}", out.receipts.iter().map(|r| format!("       {r:?}\n")).collect::<String>());
        let ended = matches!(
            (out.receipts.last(), end),
            (Some(Receipt::Confirmed(_)), _) | (Some(Receipt::Sent(_)), End::Done)
        );
        if !ended || !form.told().iter().any(|t| t == line) {
            wrong.push(format!("{step}: {:?}; the form was told {:?}", out.receipts, form.told()));
        }
        if form::front() != Some(form.theirs) {
            wrong.push(format!("{step}: {} is in front afterwards", form::in_front()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The app is busy when its list is asked for, so the list comes long after the front has gone back, or never: on macOS 26 a
/// busy app may not bring it up any more (run 52169952730). It is tried until one came up.
fn late(folder: &Path) {
    for (n, (name, after)) in [("Late", 300), ("Later", 800)].into_iter().enumerate() {
        let form = form::open(folder, n + 1);
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        engine.look(&call(), Some("Contract"), None, None);
        let (mut came, mut tries) = (0, 0);
        while came == 0 && tries < 4 {
            tries += 1;
            let from = clock::now();
            came += usize::from(one_late(&engine, &form, name, Duration::from_millis(after)));
            // What they type goes to their app.
            letter_a();
            let letters = || form.told_by(1).iter().filter(|t| *t == "a letter").count();
            form::wait("the letter", || (letters() == tries).then_some(()));
            assert!(form.told().iter().all(|t| t.starts_with("menu ")), "{:?}", form.told());
            // As long as it is looked out for, no other is opened.
            let left = Duration::from_millis(10_500).saturating_sub(clock::now().since(from));
            if came == 0 {
                std::thread::park_timeout(left);
            }
        }
        // There it came each time (40 of 40, run 52171683361), so one that never opens is a fault.
        assert!(came > 0 || !which::on_macos_15(), "{name}: no list came up in {tries} tries");
        let shown = if came == 0 { ", so what becomes of one is not shown here" } else { "" };
        println!("       {name}: its list came up {came} time in {tries}{shown}");
    }
}

/// Asks for it once, and says whether it came up. Then it came late, once, and was gone soon.
fn one_late(engine: &Engine, form: &Form, name: &str, after: Duration) -> bool {
    let (out, changes) = choose_and_watch(engine, form, name);
    println!("       the form says {:?}", form.told());
    assert_eq!(form::front(), Some(form.theirs));
    // The time in front can be over before the list is asked for. Then nothing may come up.
    let asked = !out.text.contains("There wasn't enough time in front");
    let told = matches!(out.receipts.last(), Some(Receipt::Failed(r)) if r.words.contains("may still open"));
    assert!(told || !asked, "the agent has to know");
    match changes[..] {
        [] => false,
        [came, went] => {
            assert!(asked, "it was asked for, and nobody was told");
            assert!(came >= after, "it wasn't late");
            assert!(went - came < Duration::from_millis(500), "it stayed open");
            true
        }
        _ => panic!("it comes up once, and goes: {changes:?}"),
    }
}

/// Chooses in this list, and says how the step ended and when the list came up and went, by a clock of the test's own.
fn choose_and_watch(engine: &Engine, form: &Form, name: &str) -> (Outcome, Vec<Duration>) {
    let (run, from) = (form.run, clock::now());
    let watch = std::thread::spawn(move || {
        let mut changes: Vec<Duration> = Vec::new();
        while clock::now().since(from) < Duration::from_secs(4) {
            let menus = form::on_level(CGWindowLevelKey::PopUpMenuWindowLevelKey);
            if menus.iter().any(|w| w.1 == run) == changes.len().is_multiple_of(2) {
                changes.push(clock::now().since(from));
            }
            std::thread::park_timeout(Duration::from_millis(2));
        }
        changes
    });
    let out = engine.act(&call(), "Contract", &json!([{"do": "choose", "target": name, "text": "Team"}]));
    println!("       {name}: over after {:?}, {:?}", clock::now().since(from), out.receipts);
    let changes = watch.join().unwrap();
    println!("       its list came and went after {changes:.0?}");
    (out, changes)
}

/// The key as from the hardware.
fn letter_a() {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), 0, down);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        std::thread::park_timeout(Duration::from_millis(20));
    }
}

/// The first look has the page, or says that there is more to come. Never the bare window as if that were all.
fn starts(folder: &Path) {
    let page = folder.join("page.html");
    std::fs::write(&page, "<!doctype html><title>Shop</title><button>Buy</button>").unwrap();
    let mut open = Command::new("open");
    open.args(["-g", "-a", "Google Chrome", "-n", "--args", "--no-first-run", "--no-default-browser-check"]);
    let profile = format!("--user-data-dir={}", folder.join("profile").display());
    open.arg(&profile).arg(&page);
    assert!(open.status().unwrap().success());
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let (from, mut whole) = (clock::now(), false);
    while !whole && clock::now().since(from) < Duration::from_secs(30) {
        let look = engine.look(&call(), Some("Google Chrome"), None, None);
        let (page, partial) = (look.text.contains("\"Buy\""), look.text.contains("still loading"));
        println!(
            "       after {:?}: failed {}, page {page}, still loading {partial}",
            clock::now().since(from),
            look.failed
        );
        let bare = !look.failed && !page && !partial && look.text.contains("Address and search bar");
        assert!(!bare, "a bare window passed off as all there is:\n{}", text(&look));
        whole = page && !partial;
        std::thread::park_timeout(Duration::from_millis(100));
    }
    // The next test looks for a Chrome of its own.
    let _ = Command::new("pkill").args(["-f", "--", &profile]).status();
    assert!(whole, "the page never came");
}
