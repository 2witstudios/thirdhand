//! The whole engine on a real Mac: looks, steps and their receipts, on the form behind someone else's app and in a Chrome
//! that has just started. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test engine -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::receipt::Receipt;
use engine::rules::{Caller, Level};
use engine::{Call, Engine, Limits, Outcome};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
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
        let tests: [(&str, Test); 2] = [("the list", lists), ("the form", works)];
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

#[allow(dead_code)]
const UNUSED: Test = starts;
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
    let steps: [(Value, End, &str); 8] = [
        (json!({"do": "type", "target": "Name", "text": "Ada"}), End::Done, "Name=Ada"),
        (json!({"do": "click", "target": "News"}), End::Confirmed, "News=on"),
        (json!({"do": "choose", "target": "Plan", "text": "Team"}), End::Confirmed, "Plan=Team"),
        (json!({"do": "click", "target": "Go"}), End::Done, "Go"),
        (json!({"do": "wait", "target": "Went"}), End::Confirmed, "Go"),
        (json!({"do": "menu", "target": "File > Export > As text"}), End::Done, "Export"),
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

fn type_a_letter() {
    use objc2_core_graphics::*;
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), 0, down);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn lists(folder: &Path) {
    form::build(folder);
    for n in 0..48 {
        let how = ["old", "new", "old short", "new short"][n % 4];
        // SAFETY: a trial, and nothing else reads it at this moment.
        unsafe { std::env::set_var("THIRDHAND_LIST", how) };
        let form = form::open(folder, 100 + n);
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        engine.look(&call(), Some("Contract"), None, None);
        let from = clock::now();
        let out = engine.act(&call(), "Contract", &json!([{"do": "choose", "target": "Plan", "text": "Team"}]));
        println!("RESULT {how} {:?} {} lendings {:?}", clock::now().since(from), out.borrowed.len(), out.receipts);
        std::thread::sleep(Duration::from_millis(1000));
        type_a_letter();
        std::thread::sleep(Duration::from_millis(200));
        println!(
            "RESULT {how} told {:?}, theirs told {:?}, theirs in front {}",
            form.told(),
            form.told_by(1),
            form::front() == Some(form.theirs)
        );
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
