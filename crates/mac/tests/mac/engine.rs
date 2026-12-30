//! The whole engine on a real Mac: looks, steps and their receipts, on the form behind someone else's app and in a Chrome
//! that has just started. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test engine -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod dies;
mod form;
mod lists;
mod missing;
mod named;
mod saved;
// Only a little of it is used here.
#[allow(dead_code)]
mod seen;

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
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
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
        let tests: [(&str, Test); 16] = [
            ("the form", works),
            ("a control has the name it says it has, or none", named::by_the_text_it_names),
            (SAVED, saved::what_stood_there_before),
            ("a list that comes late is waited for, and shut", late),
            ("a list that comes after a click elsewhere is shut", lists::after_a_click),
            ("a list that is slow to shut, and no Escape in the form", lists::slow_to_shut),
            ("a list that the person shuts, and no Escape of ours in the form", lists::they_shut_it),
            ("a list that won't shut is told as open", lists::stands),
            ("a list whose window is kept out of sight is shut", lists::kept),
            ("a list on the desktop they left is still open", lists::left_behind),
            ("what the person chooses in our list isn't ours", theirs_in_our_list),
            ("their windows lie as before after a list", their_windows),
            ("an app that ends while it has the front from us", dies::in_a_lending),
            ("an app that the agent quits", dies::by_a_step),
            ("a Chrome just started", starts),
            ("a Chrome whose page is gone for good", missing::for_good),
        ];
        // Run once more without the line that tells of such a field: then this row alone.
        let planted = std::env::var("THIRDHAND_PLANTED").is_ok();
        let failed =
            tests.into_iter().filter(|(name, _)| !planted || *name == SAVED).filter(|(name, test)| {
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
const SAVED: &str = "a text that its app may not have is told as that";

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

/// From behind a list may take its time, as long as it is there for a moment only. One that takes longer than a call is shut when it
/// comes, and so is one that the person no longer waits for.
fn late(folder: &Path) {
    let form = form::open(folder, 50);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    engine.look(&call(), Some("Contract"), None, None);
    let mut wrong = Vec::new();
    for (name, after, typing) in [
        ("Quick", 0, false),
        ("Late", 300, false),
        ("Later", 800, false),
        ("Later", 800, true),
        ("Latest", 2200, false),
    ] {
        let told = form.told().len();
        let hand = typing.then(|| {
            std::thread::spawn(|| {
                std::thread::park_timeout(Duration::from_millis(500));
                letter_a();
            })
        });
        let (out, changes) = choose_and_watch(&engine, &form, name);
        hand.into_iter().for_each(|hand| hand.join().unwrap());
        let told = form.told().split_off(told);
        println!("       the form says {told:?}");
        let chosen: Vec<_> = told.iter().filter(|t| !t.starts_with("menu ")).collect();
        let comes = !typing && after < 1000;
        let ended = match out.receipts.last() {
            Some(Receipt::Confirmed(_)) => comes,
            Some(Receipt::Failed(r)) => !comes && r.words.contains("may still open"),
            _ => false,
        };
        let right = if comes { chosen == [&format!("{name}=Business")] } else { chosen.is_empty() };
        let [came, went] = changes[..] else {
            wrong.push(format!("{name}, typing {typing}: it has to come up once, and go: {changes:?}"));
            continue;
        };
        let soon = came >= Duration::from_millis(after) && went - came < Duration::from_millis(300);
        let front = form::front() == Some(form.theirs) && !told.iter().any(|t| t.ends_with("active: true"));
        // A key from before the list was there went to their own app.
        if !(ended && right && soon && front && out.borrowed.is_empty() && !out.text.contains(KEY_WENT)) {
            wrong.push(format!("{name}, typing {typing}: {ended} {right} {soon} {front} {:?}", out.receipts));
        }
        std::thread::park_timeout(Duration::from_millis(1100));
    }
    // What they typed went to their app.
    if form.told_by(1).iter().filter(|t| *t == "a letter").count() != 1 {
        wrong.push(format!("their app was told {:?}", form.told_by(1)));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How the engine says that a key of the person's may have gone to the app.
const KEY_WENT: &str = "A key of the person's came";

/// Down and Return of theirs choose in the list that we opened. That is never taken for our choice. The last five times their app is
/// in full screen, so the list is on another desktop: it takes their keys there too, and they can't see it.
fn theirs_in_our_list(folder: &Path) {
    let form = form::open(folder, 51);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    engine.look(&call(), Some("Contract"), None, None);
    let mut chosen = 0;
    for n in 0..10 {
        if n == 5 {
            let whole = Command::new("kill").args(["-USR2", &form.theirs.to_string()]).status().unwrap();
            assert!(whole.success());
            form::wait("full screen", || form.told_by(1).iter().any(|t| t == "full screen").then_some(()));
            std::thread::park_timeout(Duration::from_secs(2));
        }
        let told = form.told().len();
        let steps = json!([{"do": "choose", "target": "Quick", "text": "Business"}]);
        let out = std::thread::scope(|s| {
            s.spawn(|| {
                let open = || form.told()[told..].iter().any(|t| t.starts_with("menu begins")).then_some(());
                form::wait("the list", open);
                [125, 36].into_iter().for_each(|code| press(code, 1));
            });
            engine.act(&call(), "Contract", &steps)
        });
        std::thread::park_timeout(Duration::from_millis(1200));
        let told: Vec<_> =
            form.told().split_off(told).into_iter().filter(|t| !t.starts_with("menu ")).collect();
        println!("       {n}: the form says {told:?}, {:?}\n{}", out.receipts, text(&out));
        chosen += usize::from(!told.is_empty());
        assert!(!out.receipts.iter().any(|r| matches!(r, Receipt::Confirmed(_))), "it may be theirs");
        assert!(out.text.contains(KEY_WENT), "nobody was told");
        // What stands there now, which isn't what was asked for.
        let now = told.last().map_or("Free", |t| t.trim_start_matches("Quick="));
        assert!(out.text.contains(&format!("popupbutton \"Quick\" = \"{now}\"")), "it doesn't show {now}");
        assert_eq!(form::front(), Some(form.theirs));
        engine.act(&call(), "Contract", &json!([{"do": "choose", "target": "Quick", "text": "Free"}]));
        std::thread::park_timeout(Duration::from_millis(1100));
    }
    println!("       they chose in our list {chosen} times in 10");
}

/// The apps of an earlier test that still run, each with its process. Their windows would lie among those of this one.
fn left_over(form: &Form) -> Vec<String> {
    let all = Command::new("ps").args(["-axo", "pid=,comm="]).output().unwrap();
    let app = |line: &str| {
        let (pid, program) = line.trim().split_once(' ')?;
        let name = program.rsplit('/').next()?;
        let ours =
            ["Contract", "Someone", "Slow"].contains(&name) && program.contains(".app/Contents/MacOS/");
        let now = [form.run, form.theirs].iter().any(|run| run.to_string() == pid);
        (ours && !now).then(|| format!("{name}, {pid}"))
    };
    String::from_utf8_lossy(&all.stdout).lines().filter_map(app).collect()
}

/// A list from behind brings its app's window over theirs for a moment. After it they lie as before: with Finder's between two of
/// theirs, with their app on a desktop of its own, and with the form on one, where the person isn't.
fn their_windows(folder: &Path) {
    let mut wrong = Vec::new();
    for (n, how) in ["Finder's between theirs", "their app in full screen", "the form in full screen"]
        .into_iter()
        .enumerate()
    {
        let form = form::open(folder, 60 + n);
        let bring = |pid: u32| {
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32).unwrap();
            app.activateWithOptions(NSApplicationActivationOptions::empty());
            form::wait("it to be in front", || (form::front() == Some(pid)).then_some(()));
        };
        let signal = |name: &str, pid: u32| {
            assert!(Command::new("kill").args([name, &pid.to_string()]).status().unwrap().success());
        };
        if n == 0 {
            signal("-USR1", form.theirs);
            form::wait("two windows", || form.told_by(1).iter().any(|t| t == "two windows").then_some(()));
            assert!(Command::new("open").arg(std::env::temp_dir()).status().unwrap().success());
            form::wait("Finder in front", || form::front().filter(|f| *f != form.theirs));
        } else {
            if n == 2 {
                bring(form.run);
            }
            signal("-USR2", [form.theirs, form.run][n - 1]);
            form::wait("full screen", || {
                form.told_by(2 - n).iter().any(|t| t == "full screen").then_some(())
            });
        }
        bring(form.theirs);
        // A change of desktops takes its time to be drawn.
        std::thread::park_timeout(Duration::from_secs(2));
        let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
        engine.look(&call(), Some("Contract"), None, None);
        let left = left_over(&form);
        assert!(left.is_empty(), "{how}: still there from an earlier test: {}", left.join(", "));
        let before = form::lying();
        println!("       {how}: {before:?}, the form is {}, theirs {}", form.run, form.theirs);
        for want in ["Business", "Team", "Business"] {
            let told = form.told().len();
            let steps = json!([{"do": "choose", "target": "Quick", "text": want}]);
            let out = engine.act(&call(), "Contract", &steps);
            let (from, mut last) = (clock::now(), Vec::new());
            while clock::now().since(from) < Duration::from_millis(1200) {
                let now: Vec<_> = form::lying().into_iter().filter(|w| before.contains(w)).collect();
                if now != last {
                    println!("       {:.0?} after it {now:?}", clock::now().since(from));
                    last = now;
                }
                std::thread::park_timeout(Duration::from_millis(5));
            }
            let told = form.told().split_off(told);
            println!("       {want}: {:?}, the form says {told:?}", out.receipts);
            let chosen = matches!(out.receipts.last(), Some(Receipt::Confirmed(_)));
            let front = form::front();
            if !chosen || last != before || front != Some(form.theirs) || !out.borrowed.is_empty() {
                wrong
                    .push(format!("{how}, {want}: {:?}, windows {last:?}, in front {front:?}", out.receipts));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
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
    let out = engine.act(&call(), "Contract", &json!([{"do": "choose", "target": name, "text": "Business"}]));
    println!("       {name}: over after {:?}, {:?}", clock::now().since(from), out.receipts);
    let changes = watch.join().unwrap();
    println!(
        "       its list came and went after {} ms",
        changes.iter().map(|c| format!("{:.1}", c.as_secs_f64() * 1000.0)).collect::<Vec<_>>().join(" and ")
    );
    (out, changes)
}

/// The key as from the hardware.
fn letter_a() {
    press(0, 20);
}

fn press(code: u16, for_ms: u64) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, down);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        std::thread::park_timeout(Duration::from_millis(for_ms));
    }
}

/// The first look has the page, or says that there is more to come. Never the bare window as if that were all.
fn starts(folder: &Path) {
    let page = folder.join("page.html");
    std::fs::write(&page, "<!doctype html><title>Shop</title><button>Buy</button><input title=Note>")
        .unwrap();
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
    // A page's field gets the text, and nothing is said of leaving it: what pages do then wasn't measured.
    let steps = json!([{"do": "type", "target": "Note", "text": "Ada"}]);
    let out = whole.then(|| engine.act(&call(), "Google Chrome", &steps));
    out.iter().for_each(|out| println!("{}", text(out)));
    // The next test looks for a Chrome of its own.
    let _ = Command::new("pkill").args(["-f", "--", &profile]).status();
    let out = out.expect("the page never came");
    assert!(!out.failed && saved::said(&out) == 0, "{}", out.text);
}
