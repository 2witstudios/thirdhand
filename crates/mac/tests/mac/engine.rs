//! The whole engine on a real Mac: looks, steps and their receipts, on the form behind someone else's app and in a Chrome
//! that has just started. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test engine -- --ignored`.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;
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
        let tests: [(&str, Test); 3] = [
            ("a list while they type without a pause", types),
            ("Electron from its first contact", electron),
            ("a Chrome page that never finishes", never_done),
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
    let asked = !out.text.contains("The app doesn't answer.");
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

fn key_a() {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), 0, down);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        std::thread::park_timeout(Duration::from_millis(12));
    }
}

/// Someone types all the time: 8 to 20 keys, 100 to 280 ms apart, then thinks for 400 to 900 ms.
fn types(folder: &Path) {
    form::build(folder);
    let form = form::open(folder, 0);
    let (mut lost_all, mut sent_all, mut opened) = (0, 0, 0);
    let mut seed = 7u64;
    for n in 0..40 {
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        engine.look(&call(), Some("Contract"), None, None);
        let before = form.told_by(1).iter().filter(|t| *t == "a letter").count();
        let menus_before = form.told().len();
        let stop = std::sync::atomic::AtomicBool::new(false);
        let run = form.run;
        let from = clock::now();
        let (out, took, keys, changes) = std::thread::scope(|s| {
            let typed = s.spawn(|| {
                let mut keys = Vec::new();
                let mut next = |least: u64, most: u64| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    least + (seed >> 33) % (most - least)
                };
                while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                    for _ in 0..next(8, 20) {
                        keys.push(clock::now().since(from));
                        key_a();
                        std::thread::park_timeout(Duration::from_millis(next(76, 256)));
                    }
                    std::thread::park_timeout(Duration::from_millis(next(200, 700)));
                }
                keys
            });
            let watch = s.spawn(|| {
                let mut changes: Vec<Duration> = Vec::new();
                while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                    let menus = form::on_level(CGWindowLevelKey::PopUpMenuWindowLevelKey);
                    if menus.iter().any(|w| w.1 == run) == changes.len().is_multiple_of(2) {
                        changes.push(clock::now().since(from));
                    }
                    std::thread::park_timeout(Duration::from_millis(2));
                }
                changes
            });
            std::thread::park_timeout(Duration::from_millis(500));
            let which = if n % 2 == 0 { "Team" } else { "Free" };
            let out = engine.act(&call(), "Contract", &json!([{"do": "choose", "target": "Plan", "text": which}]));
            let took = clock::now().since(from);
            std::thread::park_timeout(Duration::from_millis(600));
            stop.store(true, std::sync::atomic::Ordering::SeqCst);
            (out, took, typed.join().unwrap(), watch.join().unwrap())
        });
        std::thread::park_timeout(Duration::from_millis(300));
        let got = form.told_by(1).iter().filter(|t| *t == "a letter").count() - before;
        let around: Vec<_> = changes.first().map_or(Vec::new(), |came| {
            keys.iter().map(|k| k.as_millis() as i64 - came.as_millis() as i64).filter(|k| (-700..900).contains(k)).collect()
        });
        sent_all += keys.len();
        lost_all += keys.len().saturating_sub(got);
        opened += usize::from(!changes.is_empty());
        println!("try {n}: over after {took:.0?}, list came and went {changes:.0?}, keys sent {}, arrived {got}, keys around the list in ms {around:?}", keys.len());
        println!("       form: {:?}", &form.told()[menus_before..]);
        println!("       {:?}, front {}", out.receipts, if form::front() == Some(form.theirs) { "theirs" } else { "NOT THEIRS" });
        println!("       {}", out.text.replace('\n', " / ").chars().take(700).collect::<String>());
    }
    println!("in all: {opened} of 40 lists opened, {lost_all} of {sent_all} keys lost");
}

/// Reads it again and again, and says when what it says changes.
fn follow(mac: &Mac, name: &str, from: engine::hands::Moment, long: Duration, there: &str) {
    use engine::hands::{Hands, Scope};
    let (mut last, mut bare, mut reads) = (String::new(), 0, 0);
    while clock::now().since(from) < long {
        let now = match mac.find(name) {
            None => "not running".into(),
            Some(app) => match mac.read(&app, Scope::Whole, clock::now() + engine::hands::LONGEST_CALL) {
                Ok(view) => {
                    reads += 1;
                    let has = view.controls.iter().any(|c| c.label == there);
                    let page = view.controls.iter().filter(|c| c.place.is_page()).count();
                    if !has && !view.loading && !view.controls.is_empty() {
                        bare += 1;
                    }
                    format!("{} controls, {} on a page, it is there: {has}, loading: {}", if view.controls.is_empty() { "no" } else { "some" }, if page > 0 { "some" } else { "none" }, view.loading)
                }
                Err(why) => format!("{why:?}"),
            },
        };
        if now != last {
            println!("       {:>6} ms: {now}", clock::now().since(from).as_millis());
            last = now;
        }
        std::thread::park_timeout(Duration::from_millis(30));
    }
    println!("       {reads} reads, {bare} passed off a window without its page as all there is; at the end: {last}");
}

fn electron(folder: &Path) {
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../proof/apps/electron"));
    let app = root.join("node_modules/electron/dist/Electron.app");
    for n in 0..5 {
        // Asked for the first time at once, a second after it is there, or as a later one of the same hands.
        let mac = Mac::default();
        let from = clock::now();
        let mut open = Command::new("open");
        open.args(["-g", "-n"]).arg(&app).arg("--args").arg(&root).arg(format!("Probe{n}")).arg(folder.join(format!("electron{n}.log")));
        assert!(open.status().unwrap().success());
        if n % 2 == 1 {
            std::thread::park_timeout(Duration::from_secs(4));
        }
        println!("Electron {n}, {}", if n % 2 == 1 { "first read 4 s after its start" } else { "read from its start" });
        follow(&mac, "Electron", from, Duration::from_secs(14), "Newsletter");
        let _ = Command::new("pkill").args(["-f", "node_modules/electron/dist"]).status();
        std::thread::park_timeout(Duration::from_millis(1500));
    }
}

/// A page whose picture, or frame, or request is never answered.
fn never_done(folder: &Path) {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = silent.local_addr().unwrap().port();
    std::thread::spawn(move || silent.incoming().flatten().for_each(std::mem::forget));
    for (n, (kind, what)) in [
        ("nothing", String::new()),
        ("a picture", format!("<img src='http://127.0.0.1:{port}/x.png' alt=Picture>")),
        ("a frame", format!("<iframe src='http://127.0.0.1:{port}/'></iframe>")),
        ("a request", format!("<script>fetch('http://127.0.0.1:{port}/')</script>")),
        ("a script", format!("<script async src='http://127.0.0.1:{port}/x.js'></script>")),
    ].into_iter().enumerate() {
        let page = folder.join(format!("never{n}.html"));
        std::fs::write(&page, format!("<!doctype html><title>Shop</title><button>Buy</button>{what}")).unwrap();
        let profile = format!("--user-data-dir={}", folder.join(format!("never{n}")).display());
        let from = clock::now();
        let mut open = Command::new("open");
        open.args(["-g", "-n", "-a", "Google Chrome", "--args", "--no-first-run", "--no-default-browser-check"]);
        assert!(open.arg(&profile).arg(&page).status().unwrap().success());
        println!("Chrome, {kind} is never answered");
        follow(&Mac::default(), "Google Chrome", from, Duration::from_secs(16), "Buy");
        let _ = Command::new("pkill").args(["-f", "--", &profile]).status();
        std::thread::park_timeout(Duration::from_millis(1500));
    }
}
