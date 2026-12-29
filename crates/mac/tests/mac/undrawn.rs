//! A page that nobody can see isn't told and not used, since it may be old, and one that has just come back only once it has been in sight
//! for a while. The page changes each time it is hidden, and its script is busy just as it is seen again: without that wait a look has its
//! button as it was, and a press goes to what it has become. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test undrawn -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod covered;
// Only a little of it is used here.
#[allow(dead_code)]
mod form;
mod hardware;
mod kept;
mod raw;
mod shop;

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{COVERED, Call, Engine, Limits, MINIMISED, Outcome};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;
use serde_json::{Value, json};
use shop::{SLOW, mark, number, pause, said, serve};

const ROUNDS: usize = 20;
/// The way on from a page that others cover.
const IN_SIGHT: &str = "A piece of its window has to be in sight";

/// Nobody is there to answer.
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
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens browsers. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this opens browsers: only on a hosted machine");
    assert!(
        !hardware::holds(),
        "an earlier test left a key like Command held, so no step would get the front"
    );
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let folder = std::env::temp_dir().join(format!("thirdhand-undrawn-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let port = serve();
        // Run once more with the 3 seconds taken out of the hands (`mac-hands.yml`): then the same rounds have to go wrong.
        let planted = std::env::var("THIRDHAND_PLANTED").is_ok();
        let browsers = if planted || std::env::var("THIRDHAND_ONLY").is_ok() {
            &["Google Chrome"][..]
        } else {
            &["Safari", "Google Chrome"]
        };
        let failed = browsers.iter().filter(|browser| {
            let ok = catch_unwind(AssertUnwindSafe(|| tries(browser, &folder, port, planted))).is_ok();
            println!("{} {browser}", if ok { "ok    " } else { "FAILED" });
            // One that failed leaves its cover over the next browser.
            for open in ["Cover", browser] {
                let _ = Command::new("pkill").args(["-KILL", "-x", open]).status();
            }
            pause(2000);
            !ok
        });
        std::process::exit(i32::from(failed.count() > 0));
    });
    front::turn(main);
}

struct Trial {
    browser: &'static str,
    engine: Engine,
    pid: i32,
    folder: std::path::PathBuf,
    /// Whether the hands don't wait, so that rounds have to go wrong, and how many did in this row.
    planted: bool,
    wrong: Cell<usize>,
    rounds: usize,
    /// Rounds that go wrong are only counted, for hands without the mend, and how much more often some rows are gone through.
    counts: Cell<bool>,
    times: usize,
    /// What was said before is another browser's.
    began: usize,
}

fn tries(browser: &'static str, folder: &Path, port: u16, planted: bool) {
    let cover = folder.join("cover");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/cover.swift");
    let built = Command::new("swiftc").args(["-swift-version", "5", source, "-o"]).arg(&cover).status();
    assert!(built.unwrap().success());
    form::bundle(folder, &cover, "Cover");
    let began = mark();
    let mut open = Command::new("open");
    open.args(["-a", browser]);
    let profile = format!("--user-data-dir={}", folder.join("profile").display());
    if browser != "Safari" {
        open.args(["-n", "--args", "--no-first-run", "--no-default-browser-check", &profile]);
    }
    assert!(open.arg(format!("http://127.0.0.1:{port}/")).status().unwrap().success());
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let pid = form::wait("the browser", || {
        let all = Command::new("ps").args(["-axo", "pid=,command="]).output().unwrap();
        let all = String::from_utf8_lossy(&all.stdout).into_owned();
        let its = |l: &&str| match browser {
            "Safari" => l.contains("Safari.app/Contents/MacOS/Safari"),
            _ => l.contains("MacOS/Google Chrome") && l.contains(&profile) && !l.contains("--type="),
        };
        all.lines().find(its)?.split_whitespace().next()?.parse().ok()
    });
    let t = Trial {
        browser,
        engine,
        pid,
        folder: folder.to_owned(),
        planted,
        wrong: Cell::new(0),
        rounds: if planted { ROUNDS / 2 } else { ROUNDS },
        counts: Cell::new(std::env::var("THIRDHAND_COUNTS").is_ok()),
        times: std::env::var("THIRDHAND_TIMES").map_or(1, |n| n.parse().unwrap()),
        began,
    };
    t.until("\"Buy 100\"");
    let (chrome, all) = (browser != "Safari", !planted);
    let rows: [(&str, bool, &dyn Fn()); 11] = [
        ("steadily", all, &|| t.steadily()),
        ("covered", all, &|| t.covered()),
        ("refused", all && chrome, &|| t.refused()),
        ("returns", all && chrome, &|| t.returns()),
        ("looks", chrome, &|| t.looks()),
        ("turns", chrome, &|| t.turns(&profile, port)),
        ("back", true, &|| t.back(port)),
        ("unread", all, &|| t.unread(port)),
        ("links", all, &|| t.links(port)),
        ("across", all, &|| t.across(port)),
        ("ahead", all && chrome && t.times > 1, &|| t.ahead(port)),
    ];
    // A red one keeps none of the others from being gone through. What it leaves behind can make the next one red too, so the first counts.
    let mut red = Vec::new();
    let only = std::env::var("THIRDHAND_ONLY").unwrap_or_default();
    let wanted = |name: &str| only.is_empty() || only.split(' ').any(|o| o == name);
    for (name, _, row) in rows.iter().filter(|(name, goes, _)| *goes && wanted(name)) {
        t.wrong.set(0);
        let ok = catch_unwind(AssertUnwindSafe(row)).is_ok();
        println!("       {browser}, row {name}: {}", if ok { "ok" } else { "RED" });
        if !ok {
            red.push(*name);
            let _ = Command::new("pkill").args(["-x", "Cover"]).status();
        }
    }
    let _ = Command::new("kill").arg(pid.to_string()).status();
    // Its page may still say something as it goes.
    pause(2000);
    assert!(red.is_empty(), "red: {red:?}");
}

impl Trial {
    fn look(&self) -> Outcome {
        self.engine.look(&call(), Some(self.browser), None, None)
    }

    fn act(&self, steps: &Value) -> Outcome {
        self.engine.act(&call(), self.browser, steps)
    }

    fn until(&self, has: &str) {
        let from = clock::now();
        while !self.look().text.contains(has) {
            assert!(clock::now().since(from) < Duration::from_secs(40), "no {has}: {}", self.look().text);
            pause(100);
        }
    }

    /// The page as it says that it is now.
    fn now(&self) -> u64 {
        said(self.began, "changed ", 0).map_or(100, |l| number(&l))
    }

    /// One that stays in sight is waited for once, and never again.
    fn steadily(&self) {
        let mut longest = Duration::ZERO;
        for n in 0..ROUNDS {
            let from = clock::now();
            let look = self.look();
            longest = longest.max(clock::now().since(from));
            assert!(look.text.contains("\"Buy 100\""), "look {n}: {}", look.text);
            let from = mark();
            let step = self.act(&json!([{"do": "click", "target": "Buy 100"}]));
            assert!(!step.failed, "{}", step.text);
            assert_eq!(said(from, "pressed ", 2000).as_deref(), Some("pressed 100 100"));
            pause(if n % 5 == 0 { 3000 } else { 200 });
        }
        println!("       {}, in sight: {ROUNDS} looks, the longest {longest:?}", self.browser);
        assert!(longest < Duration::from_millis(1500), "a page in sight was waited for");
    }

    fn hidden(&self, why: &str) {
        let (step, seen) = (self.act(&json!([{"do": "click", "target": "Buy"}])), self.look());
        println!("       {}\n       {}", step.text, seen.text);
        // From the front to the back, each with whose it is.
        println!("       the browser is {}, the windows: {:?}", self.pid, form::lying());
        assert!(!seen.text.contains("\"Buy "), "a page that isn't drawn was told");
        assert!(seen.text.contains(why), "the look doesn't say why");
        assert!(step.failed && step.text.contains(why), "the step doesn't say why");
        let blind = self.act(&json!([{"do": "press", "target": "cmd+r"}]));
        let way = if why == COVERED { IN_SIGHT } else { "`front`" };
        assert!(blind.failed && blind.text.contains(way), "the way on isn't named: {}", blind.text);
    }

    /// How a row came out: none wrong, and some if nobody waited.
    fn row(&self, what: &str) {
        let wrong = self.wrong.take();
        println!("       {}, {what}: {wrong} wrong, with the wait taken out: {}", self.browser, self.planted);
        let right = if self.planted { wrong >= 2 } else { wrong == 0 };
        assert!(self.counts.get() || right, "{what}: {wrong} wrong");
    }

    fn refused(&self) {
        let from = mark();
        self.covers();
        assert!(said(from, "changed ", 10_000).is_some(), "the page wasn't hidden");
        self.hidden(COVERED);
        self.uncovers();
        self.until(&format!("\"Buy {}\"", self.now()));
        let from = mark();
        raw::minimises(self.pid, true);
        assert!(said(from, "changed ", 10_000).is_some(), "the page wasn't hidden");
        self.hidden(MINIMISED);
        // The way on takes it out of the Dock.
        let want = format!("Buy {}", self.now());
        let step = self.act(&json!([{"do": "front"}, {"do": "click", "target": want}]));
        println!("       {}", step.text);
        assert!(!step.failed && said(from, "pressed ", 2000).is_some());
        assert!(
            step.text.contains("so one of them was put back."),
            "it isn't told that a window left the Dock"
        );
        assert!(!said(self.began, "pressed ", 0).unwrap().ends_with(" 100"));
    }

    /// Covered, then `front`, then a press, of the button as it was and of what it is now. The front is only lent, so the page stays out of reach.
    /// The planted fault takes the 3 seconds out, and this doesn't get as far as those. What the refusal is for shows by the last press of
    /// each round, by a program that presses what it read.
    fn returns(&self) {
        SLOW.store(0, SeqCst);
        let mut wrong = 0;
        for n in 0..ROUNDS / 2 {
            let button = raw::find(self.pid, "AXButton", "Buy ").expect("no button");
            let (from, was) = (mark(), self.now());
            self.covers();
            let changed = said(from, "changed ", 10_000).expect("the page wasn't hidden");
            let want = if n % 2 == 0 { was } else { number(&changed) };
            let from = mark();
            let press = self.act(&json!([{"do": "front"}, {"do": "click", "target": format!("Buy {want}")}]));
            let key = self.act(&json!([{"do": "front"}, {"do": "press", "target": "cmd+r"}]));
            let heard = said(from, "pressed ", 1000);
            println!(
                "       {n}, wanted {want}, is {changed}: heard {heard:?}\n{}\n{}",
                press.text, key.text
            );
            assert_eq!(heard, None, "something was pressed in a page that nobody can see");
            assert!(press.failed && press.text.contains(COVERED), "it isn't said why");
            assert!(key.failed && key.text.contains(IN_SIGHT), "the way on isn't told");
            // On macOS 26 the page is seen while the front is lent, and changes once more about 1 s after it is hidden again.
            pause(2500);
            let (from, read) = (mark(), raw::title(&button));
            raw::press(&button);
            let heard = said(from, "pressed ", 4000);
            println!("       past the hands: read {read:?}, heard {heard:?}");
            wrong += usize::from(heard.is_some_and(|l| format!("Buy {}", number(&l)) != read));
            self.uncovers();
            self.until(&format!("\"Buy {}\"", self.now()));
        }
        println!("       past the hands: {wrong} of {} presses were wrong", ROUNDS / 2);
        assert!(wrong > ROUNDS / 4, "nothing goes wrong past the hands, so the rounds show nothing");
        self.at_once("windows", &|| self.covers(), &|| self.uncovers());
    }

    /// What the browser calls the tab whose page has this title.
    fn tab(&self, title: &str) -> String {
        let look = self.look().text;
        let its = look.split("tab \"").skip(1).filter_map(|l| l.split('"').next());
        its.map(str::to_owned).find(|l| l.contains(title)).unwrap_or_else(|| panic!("no tab {title}: {look}"))
    }

    /// The agent goes to a tab whose page has changed meanwhile and is busy as it is seen again. The window is in sight all the while.
    fn turns(&self, profile: &str, port: u16) {
        SLOW.store(500, SeqCst);
        let (mut was, mut from) = (self.now(), mark());
        let mut open = Command::new("open");
        open.args(["-a", self.browser, "-n", "--args", profile, &format!("http://127.0.0.1:{port}/other")]);
        assert!(open.status().unwrap().success());
        for n in 0..2 * self.rounds {
            let changed = said(from, "changed ", 10_000).expect("the page wasn't hidden");
            let old = n % 2 == 0;
            let want = if old { was } else { number(&changed) };
            (was, from) = (number(&changed), mark());
            let to = self.tab("Shop");
            let click = |to: &str| json!({"do": "click", "target": to});
            let out = self.act(&json!([click(&to), click(&format!("Buy {want}"))]));
            self.held(from, "another tab", (n, want), &changed, &out);
            // What it is busy for next is asked as it is hidden.
            SLOW.store(if n + 1 < self.rounds { 500 } else { 2000 }, SeqCst);
            from = mark();
            assert!(!self.act(&json!([click(&self.tab("Other"))])).failed);
        }
        said(from, "changed ", 10_000).expect("the page wasn't hidden");
        self.row("another tab");
        self.leaves();
    }

    /// The person leaves the tab and comes back between two steps of the agent, who has seen the same tab each time.
    fn leaves(&self) {
        let tab = |title| raw::find(self.pid, "AXRadioButton", title).expect("no such tab");
        let (shop, other) = (tab("Shop"), tab("Other"));
        raw::press(&shop);
        self.until(&format!("\"Buy {}\"", self.now()));
        for n in 0..self.rounds {
            SLOW.store(if n < self.rounds / 2 { 500 } else { 2000 }, SeqCst);
            let (was, from) = (self.now(), mark());
            raw::press(&other);
            let changed = said(from, "changed ", 10_000).expect("the page wasn't hidden");
            pause(600);
            let from = mark();
            raw::press(&shop);
            let want = if n % 2 == 0 { was } else { number(&changed) };
            let out = self.act(&json!([{"do": "click", "target": format!("Buy {want}")}]));
            self.held(from, "left and came back", (n, want), &changed, &out);
        }
        self.row("left and came back");
        if self.planted {
            return;
        }
        self.at_once("tabs", &|| raw::press(&other), &|| raw::press(&shop));
    }

    /// A button that it has become is pressed, and one that it was isn't.
    fn held(&self, from: usize, what: &str, (n, want): (usize, u64), changed: &str, out: &Outcome) {
        // Without the 3 seconds a press comes while the script is still busy, and is only heard afterwards.
        let busy = said(from, "free", if self.planted { 5000 } else { 0 }).is_some();
        let heard = said(from, "pressed ", 500);
        println!("       {what}, {n}, wanted {want}, is {changed}: heard {heard:?}");
        assert!(busy || said(from, "free", 0).is_some(), "it wasn't busy, or not in sight:\n{}", out.text);
        let right = (number(changed) == want).then(|| format!("pressed {want} {want}"));
        if heard.is_some() && heard != right {
            self.wrong.set(self.wrong.get() + 1);
        }
        assert!(self.planted || heard == right, "{heard:?}: {}", out.text);
    }

    /// As a program does it that doesn't wait: what stands on the button is read as soon as the page is seen again, and that is pressed.
    fn at_once(&self, what: &str, hides: &dyn Fn(), shows: &dyn Fn()) {
        let mut wrong = 0;
        for n in 0..ROUNDS / 2 {
            SLOW.store(if n % 2 == 0 { 500 } else { 2000 }, SeqCst);
            let button = raw::find(self.pid, "AXButton", "Buy ").expect("no button");
            let from = mark();
            hides();
            said(from, "changed ", 10_000).expect("the page wasn't hidden");
            let from = mark();
            shows();
            said(from, "seen", 5000).expect("it wasn't seen again");
            let read = raw::title(&button);
            raw::press(&button);
            let heard = said(from, "pressed ", 4000);
            println!("       {what} without the wait: read {read:?}, heard {heard:?}");
            wrong += usize::from(heard.is_some_and(|l| format!("Buy {}", number(&l)) != read));
        }
        println!("       {what} without the wait: {wrong} of {} presses were wrong", ROUNDS / 2);
        assert!(wrong > ROUNDS / 4, "nothing goes wrong without the wait, so the rounds above show nothing");
    }
}
