//! What an agent hears while the Mac is locked: that it is, and not that an app has no window. Nobody is asked anything, not even whether an agent may use an app, and nothing is done.
//! It locks the screen for good, so it is the last thing that a hosted machine does.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[allow(dead_code)]
mod form;

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use engine::guard::Permit;
use engine::guard::{Ask, Question, Said};
use engine::hands::{Answer, App, Event, Hands, Menu, MenuItem, Moment, Person, Scope, Trouble};
use engine::place::Place;
use engine::rules::{Caller, Level};
use engine::view::View;
use engine::{Call, Engine, Limits};
use mac_hands::{Mac, clock, front, helper};
use objc2::MainThreadMarker;
use serde_json::json;

const LOCKED: &str = "The Mac is locked. Nothing can be read or done until it is unlocked.";
/// The same as the reason why an app that was asked couldn't be read.
const UNREAD: &str = "the Mac is locked, and nothing can be read or done until it is unlocked";

/// Says yes to everything, and counts.
#[derive(Default)]
struct Yes(AtomicUsize);

/// How long this process has kept a processor busy, by all of its threads.
fn worked() -> Duration {
    unsafe extern "C" {
        fn clock() -> usize;
    }
    // SAFETY: takes nothing and gives a number: microseconds on a Mac.
    Duration::from_micros(unsafe { clock() } as u64)
}

/// The same hands, but what they say of the lock is old: it wasn't locked, and an app was in front whose person had their hands off.
/// macOS says at some time during the lock that its own window is in front, and a step would end by that before it is sent.
struct Old(Mac, Person);

impl Hands for Old {
    fn now(&self) -> Moment {
        self.0.now()
    }
    fn apps(&self) -> Vec<App> {
        self.0.apps()
    }
    fn find(&self, name: &str) -> Option<App> {
        self.0.find(name)
    }
    fn read(&self, app: &App, scope: Scope, until: Moment) -> Result<View, Trouble> {
        self.0.read(app, scope, until)
    }
    fn menu(&self, app: &App, which: Menu<'_>, until: Moment) -> Result<Vec<MenuItem>, Trouble> {
        self.0.menu(app, which, until)
    }
    fn act(&self, permit: Permit, until: Moment) -> Result<Answer, Trouble> {
        self.0.act(permit, until)
    }
    fn events(&self, app: &App, until: Moment) -> Vec<Event> {
        self.0.events(app, until)
    }
    fn awaits(&self, app: &App, page: &Place) {
        self.0.awaits(app, page);
    }
    fn person(&self) -> Person {
        self.1.clone()
    }
    fn give_back(&self) {
        self.0.give_back();
    }
}

/// Locks the Mac while the question is open, and says yes only once that is over, or after 10 s.
struct Late(AtomicUsize);

impl Ask for Late {
    fn ask(&self, question: &Question, over: &dyn Fn() -> bool) -> Said {
        println!("       asked, and then locked: {}", question.what);
        self.0.fetch_add(1, Ordering::SeqCst);
        let source = "import ctypes; ctypes.CDLL('/System/Library/PrivateFrameworks/login.framework/login').SACLockScreenImmediate()";
        assert!(Command::new("/usr/bin/python3").args(["-c", source]).status().unwrap().success());
        let from = clock::now();
        let mut longest = Duration::ZERO;
        loop {
            let began = clock::now();
            let ended = over();
            longest = longest.max(clock::now().since(began));
            if ended || clock::now().since(from) > Duration::from_secs(10) {
                break;
            }
            std::thread::park_timeout(Duration::from_millis(20));
        }
        println!(
            "       the question is over {:.0?} after the call to lock, and {longest:.0?} was the longest look",
            clock::now().since(from)
        );
        // The person's stop has to work within 100 ms, and is looked at in the same place.
        assert!(longest < Duration::from_millis(100), "a look took {longest:?} during the lock");
        assert!(over(), "the question stays open behind the lock");
        Said::Once
    }
}

impl Ask for Yes {
    fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> Said {
        println!("       asked: {}", question.what);
        self.0.fetch_add(1, Ordering::SeqCst);
        Said::Once
    }
}

pub(crate) fn main() {
    if helper::served() {
        return;
    }
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it locks the screen. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let hosted = std::env::var("RUNNER_ENVIRONMENT").is_ok_and(|e| e == "github-hosted");
    assert!(hosted, "this locks the screen: only on a hosted machine");
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let ok = std::panic::catch_unwind(all).is_ok();
        println!("{} a locked Mac is named as such", if ok { "ok    " } else { "FAILED" });
        std::process::exit(i32::from(!ok));
    });
    front::turn(main);
}

fn all() {
    let folder = std::env::temp_dir().join(format!("thirdhand-locked-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let form = form::open(&folder, 0);
    let engine = Engine::new(Arc::new(Mac::default()), Limits::default());
    let person = Yes::default();
    let call = |level| Call { caller: Caller::at(level), person: &person, cancelled: &|| false };
    let look = |app| engine.look(&call(Level::Full), Some(app), None, None);
    let press = || engine.act(&call(Level::Ask), "Contract", &json!([{"do": "click", "target": "Go"}]));

    // Unlocked: the form is read, its button is asked about and pressed, and the lock is no reason for anything.
    form::wait("the form can be read", || look("Contract").text.contains("\"Go\"").then_some(()));
    let out = press();
    assert!(!out.failed && person.0.load(Ordering::SeqCst) > 0, "unlocked: {}", out.text);
    form::wait("the button was pressed", || form.told().contains(&"Go".to_owned()).then_some(()));
    let out = look("Finder");
    println!("       Finder, unlocked: {}", out.text.lines().take(3).collect::<Vec<_>>().join(" / "));
    assert!(![LOCKED, UNREAD].iter().any(|says| out.text.contains(says)), "it isn't locked: {}", out.text);

    let runs = || Command::new("pgrep").args(["-x", "Calculator"]).status().unwrap().success();
    assert!(!runs(), "Calculator runs already, so nobody could say whether it was started");
    let mac = Mac::default();
    let mut longest = Duration::ZERO;
    for _ in 0..150 {
        let from = clock::now();
        assert!(mac.shut().is_none(), "it isn't locked");
        longest = longest.max(clock::now().since(from));
        std::thread::park_timeout(Duration::from_millis(20));
    }
    println!("       asking whether it is locked, 150 times: {longest:.0?} at most");
    // The thread that asks ends 2 s after the last call. Then nothing of it is left, and nothing runs.
    std::thread::park_timeout(Duration::from_secs(4));
    let before = worked();
    std::thread::park_timeout(Duration::from_secs(5));
    let idle = worked().saturating_sub(before);
    println!("       5 s without a call: {idle:.1?} of the processor");
    assert!(idle < Duration::from_millis(50), "it works on without a call: {idle:?}");

    let mut person_then = mac.person();
    person_then.front.app = Some(mac.find("Contract").unwrap().run);
    person_then.idle = Duration::from_secs(60);

    // The lock comes while the first question is open. The yes to that comes behind it.
    let told = form.told();
    let late = Late(AtomicUsize::new(0));
    let call_late = Call { caller: Caller::at(Level::Ask), person: &late, cancelled: &|| false };
    let out = engine.act(&call_late, "Contract", &json!([{"do": "click", "target": "Go"}]));
    println!("       a yes behind the lock: {}", out.text);
    assert!(out.failed && out.text.contains(LOCKED), "a yes behind the lock: {}", out.text);
    assert_eq!(late.0.load(Ordering::SeqCst), 1, "asked again behind the lock");
    std::thread::park_timeout(Duration::from_secs(3));

    let asked = person.0.load(Ordering::SeqCst);
    let opens = engine.look(&call(Level::Ask), Some("Calculator"), None, None);
    println!("       an app that doesn't run, locked: {}", opens.text);
    assert!(opens.failed && opens.text.contains(LOCKED), "an app that doesn't run, locked: {}", opens.text);
    // Each step looks for itself too, right before anything is sent.
    let old = Engine::new(Arc::new(Old(Mac::default(), person_then)), Limits::default());
    let opens = old.look(&call(Level::Full), Some("Calculator"), None, None);
    println!("       the same, with an old answer: {}", opens.text);
    assert!(opens.failed && opens.text.contains(LOCKED), "with an old answer: {}", opens.text);
    // And reading says so by itself, instead of that the app has no window.
    let reads = old.look(&call(Level::Full), Some("Contract"), None, None);
    println!("       an app that runs, with an old answer: {}", reads.text);
    assert!(reads.failed && reads.text.contains(UNREAD), "read with an old answer: {}", reads.text);
    for app in ["Contract", "Finder"] {
        let out = look(app);
        println!("       {app}, locked: {}", out.text);
        assert!(out.failed && out.text.contains(LOCKED), "{app}, locked: {}", out.text);
    }
    let out = press();
    println!("       a press, locked: {}", out.text);
    assert!(out.failed && out.text.contains(LOCKED), "a press, locked: {}", out.text);
    std::thread::park_timeout(Duration::from_secs(1));
    assert_eq!(person.0.load(Ordering::SeqCst), asked, "somebody was asked while it was locked");
    assert_eq!(form.told(), told, "something was done while it was locked");
    assert!(!runs(), "Calculator was started while it was locked");
}
