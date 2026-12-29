//! A page that nobody can see isn't told and not used, since it may be old, and one that has just come back only once it has been in sight
//! for a while. The page changes each time it is hidden, and its script is busy just as it is seen again: without that wait a look has its
//! button as it was, and a press goes to what it has become. It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test undrawn -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

// Only `bundle` of it is used here.
#[allow(dead_code)]
mod form;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::guard::{Ask, Question, Said};
use engine::rules::{Caller, Level};
use engine::{COVERED, Call, Engine, Limits, MINIMISED, Outcome};
use mac_hands::{Mac, clock, front};
use objc2::MainThreadMarker;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType};
use serde_json::{Value, json};

const PAGE: &str = "<!doctype html><title>Shop</title><button id=b>Buy 100</button><script>
let n = 100, slow = 0;
const say = what => fetch('/said ' + what);
document.addEventListener('visibilitychange', async () => {
  if (document.hidden) {
    slow = +await (await fetch('/slow')).text();
    n++; b.textContent = 'Buy ' + n; say('changed ' + n);
  } else {
    say('seen');
    const end = performance.now() + slow;
    while (performance.now() < end);
    say('free');
  }
});
b.onclick = () => say('pressed ' + n + ' ' + b.textContent.split(' ')[1]);
</script>";
const ROUNDS: usize = 20;

/// What the page said, in order.
static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// For how long its script is busy once it is seen again, in ms.
static SLOW: AtomicU64 = AtomicU64::new(0);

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
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let folder = std::env::temp_dir().join(format!("thirdhand-undrawn-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let port = serve();
        let failed = ["Safari", "Google Chrome"].into_iter().filter(|browser| {
            let ok = catch_unwind(AssertUnwindSafe(|| tries(browser, &folder, port))).is_ok();
            println!("{} {browser}", if ok { "ok    " } else { "FAILED" });
            !ok
        });
        std::process::exit(i32::from(failed.count() > 0));
    });
    front::turn(main);
}

fn serve() -> u16 {
    let at = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = at.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut to in at.incoming().flatten() {
            std::thread::spawn(move || {
                let mut asked = String::new();
                let _ = BufReader::new(&to).read_line(&mut asked);
                if let Some((_, what)) = asked.split_once("/said%20") {
                    let what = what.split(" HTTP").next().unwrap_or_default().replace("%20", " ");
                    SAID.lock().unwrap().push(what);
                }
                let slow = SLOW.load(SeqCst).to_string();
                let text = if asked.contains("/slow") { slow.as_str() } else { PAGE };
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close";
                let _ = write!(to, "{head}\r\nContent-Length: {}\r\n\r\n{text}", text.len());
            });
        }
    });
    port
}

fn pause(ms: u64) {
    std::thread::park_timeout(Duration::from_millis(ms));
}

/// What it said last that begins like this, from this many on.
fn said(from: usize, start: &str, most: u64) -> Option<String> {
    let end = clock::now() + Duration::from_millis(most);
    loop {
        let all = SAID.lock().unwrap();
        if let Some(line) = all[from..].iter().rfind(|l| l.starts_with(start)) {
            return Some(line.clone());
        }
        drop(all);
        if clock::now() >= end {
            return None;
        }
        pause(5);
    }
}

fn mark() -> usize {
    SAID.lock().unwrap().len()
}

fn number(line: &str) -> u64 {
    line.split(' ').nth(1).unwrap().parse().unwrap()
}

struct Trial {
    browser: &'static str,
    engine: Engine,
    pid: i32,
    folder: std::path::PathBuf,
}

fn tries(browser: &'static str, folder: &Path, port: u16) {
    let cover = folder.join("cover");
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mac/cover.swift");
    let built = Command::new("swiftc").args(["-swift-version", "5", source, "-o"]).arg(&cover).status();
    assert!(built.unwrap().success());
    form::bundle(folder, &cover, "Cover");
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
    let t = Trial { browser, engine, pid, folder: folder.to_owned() };
    t.until("\"Buy 100\"");
    t.steadily();
    if browser != "Safari" {
        t.refused();
        t.returns();
    }
    let _ = Command::new("kill").arg(pid.to_string()).status();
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
        said(0, "changed ", 0).map_or(100, |l| number(&l))
    }

    fn covers(&self) {
        let mut open = Command::new("open");
        open.arg(self.folder.join("Cover.app")).arg("--args").arg(self.folder.join("cover.pid"));
        assert!(open.status().unwrap().success());
    }

    fn uncovers(&self) {
        assert!(Command::new("pkill").args(["-x", "Cover"]).status().unwrap().success());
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
        assert!(!seen.text.contains("\"Buy "), "a page that isn't drawn was told");
        assert!(seen.text.contains(why), "the look doesn't say why");
        assert!(step.failed && step.text.contains(why), "the step doesn't say why");
        let blind = self.act(&json!([{"do": "press", "target": "cmd+r"}]));
        assert!(blind.failed && blind.text.contains("`front`"), "the way on isn't named: {}", blind.text);
    }

    fn refused(&self) {
        let from = mark();
        self.covers();
        assert!(said(from, "changed ", 10_000).is_some(), "the page wasn't hidden");
        self.hidden(COVERED);
        self.uncovers();
        self.until(&format!("\"Buy {}\"", self.now()));
        let from = mark();
        self.minimises();
        assert!(said(from, "changed ", 10_000).is_some(), "the page wasn't hidden");
        self.hidden(MINIMISED);
        // The way on takes it out of the Dock.
        let want = format!("Buy {}", self.now());
        let step = self.act(&json!([{"do": "front"}, {"do": "click", "target": want}]));
        println!("       {}", step.text);
        assert!(!step.failed && said(from, "pressed ", 2000).is_some());
        assert!(!said(0, "pressed ", 0).unwrap().ends_with(" 100"));
    }

    fn minimises(&self) {
        // SAFETY: takes any number, and what is given back belongs to us. The place for it is ours.
        let all = unsafe {
            let app = AXUIElement::new_application(self.pid);
            let mut out: *const CFType = std::ptr::null();
            let _ =
                app.copy_attribute_value(&CFString::from_static_str("AXWindows"), NonNull::from(&mut out));
            CFRetained::from_raw(NonNull::new(out.cast_mut()).expect("it tells no windows"))
        };
        let all = all.downcast::<CFArray>().unwrap();
        for n in 0..all.count() {
            // SAFETY: a list of windows, and one of those in it.
            unsafe {
                let window = &*all.value_at_index(n).cast::<AXUIElement>();
                let name = CFString::from_static_str("AXMinimized");
                let _ = window.set_attribute_value(&name, CFBoolean::new(true));
            }
        }
    }

    /// Covered, then `front`, then a press, of the button as it was and of what it is now. And the same without waiting, which has to go wrong.
    fn returns(&self) {
        let mut wrong = Vec::new();
        for slow in [500, 2000] {
            SLOW.store(slow, SeqCst);
            let (mut right, mut kept, mut longest) = (0, 0, Duration::ZERO);
            for n in 0..ROUNDS {
                let (from, was) = (mark(), self.now());
                self.covers();
                let changed = said(from, "changed ", 10_000).expect("the page wasn't hidden");
                let old = n % 2 == 0;
                let want = if old { was } else { number(&changed) };
                let (from, began) = (mark(), clock::now());
                let steps = json!([{"do": "front"}, {"do": "click", "target": format!("Buy {want}")}]);
                let out = self.act(&steps);
                longest = longest.max(clock::now().since(began));
                let heard = said(from, "pressed ", 500);
                let busy = said(from, "free", 0).is_some();
                match &heard {
                    Some(line) if old || *line != format!("pressed {want} {want}") => {
                        wrong.push(format!("busy {slow}, {n}, wanted {want}: {line}\n{}", out.text));
                    }
                    Some(_) => right += 1,
                    None => kept += 1,
                }
                println!(
                    "       busy {slow}, {n}, wanted {want}, is {changed}, was busy {busy}: heard {heard:?}"
                );
                assert!(busy, "its script wasn't busy, so the round shows nothing");
                self.uncovers();
                pause(300);
            }
            println!(
                "       busy {slow}: {right} right presses, {kept} times none, {} wrong so far, the longest {longest:?}",
                wrong.len()
            );
            assert!(right == ROUNDS / 2 && kept == ROUNDS / 2, "a way that should work didn't");
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        self.at_once();
    }

    /// As a program does it that doesn't wait: what stands on the button is read as soon as the window is back, and that is pressed.
    fn at_once(&self) {
        let mut wrong = 0;
        for n in 0..ROUNDS / 2 {
            SLOW.store(if n % 2 == 0 { 500 } else { 2000 }, SeqCst);
            let button = self.button().expect("no button");
            let from = mark();
            self.covers();
            said(from, "changed ", 10_000).expect("the page wasn't hidden");
            let from = mark();
            self.uncovers();
            said(from, "seen", 5000).expect("it wasn't seen again");
            let read = title(&button);
            // SAFETY: a button, and an action that every button has.
            let _ = unsafe { button.perform_action(&CFString::from_static_str("AXPress")) };
            let heard = said(from, "pressed ", 4000);
            println!("       without the wait: read {read:?}, heard {heard:?}");
            wrong += usize::from(heard.is_some_and(|l| format!("Buy {}", number(&l)) != read));
        }
        println!("       without the wait {wrong} of {} presses were wrong", ROUNDS / 2);
        assert!(wrong > ROUNDS / 4, "nothing goes wrong without the wait, so the rounds above show nothing");
    }

    fn button(&self) -> Option<CFRetained<AXUIElement>> {
        // SAFETY: takes any number.
        let mut open = vec![unsafe { AXUIElement::new_application(self.pid) }];
        while let Some(el) = open.pop() {
            if title(&el).starts_with("Buy ") {
                return Some(el);
            }
            let Some(all) = get(&el, "AXChildren").and_then(|v| v.downcast::<CFArray>().ok()) else {
                continue;
            };
            for n in 0..all.count() {
                // SAFETY: a list of elements, and one of those in it, kept for longer than the list is.
                open.extend(unsafe {
                    NonNull::new(all.value_at_index(n).cast_mut().cast()).map(|p| CFRetained::retain(p))
                });
            }
        }
        None
    }
}

fn get(el: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    unsafe {
        let _ = el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

fn title(el: &AXUIElement) -> String {
    let text = |name| Some(get(el, name)?.downcast_ref::<CFString>()?.to_string()).filter(|t| !t.is_empty());
    text("AXTitle").or_else(|| text("AXDescription")).unwrap_or_default()
}
