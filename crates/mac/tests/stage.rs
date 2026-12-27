//! What the Mac hands do on a real desktop, with a form behind someone else's app.
//! It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test stage -- --ignored`.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use form::Form;
use hands::{LONGEST_CALL, Moment, Ticket, Who};
use mac_hands::{clock, front};
use objc2::MainThreadMarker;
use objc2_app_kit::NSRunningApplication;

type Test = fn(&Form);

const ALL: [(&str, Test); 8] = [
    ("the form opens behind another app", opens_behind),
    ("the front is lent and goes back", lends),
    ("the front goes back from an app that hangs, and stays", hangs),
    ("the front stays when an app hangs as soon as it is up", hangs_at_once),
    ("a hidden app comes forward", hidden),
    ("whoever the person chose since stays in front", chosen),
    ("an app that ends while it has the front", ends),
    ("it hears of the front without working for it", idles),
];

fn main() {
    if !std::env::args().any(|a| a == "--ignored") {
        println!("not run: it opens windows and takes the front. `-- --ignored` runs it on a hosted Mac");
        return;
    }
    let main = MainThreadMarker::new().unwrap();
    front::watch(main);
    std::thread::spawn(|| {
        let done = catch_unwind(all).unwrap_or(false);
        std::process::exit(i32::from(!done));
    });
    front::turn(main);
}

/// Runs every test on a form of its own, and says whether all passed.
fn all() -> bool {
    let folder = std::env::temp_dir().join(format!("thirdhand-stage-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let failed = ALL.iter().enumerate().filter(|(n, (name, test))| {
        let began = clock::now();
        let ok = catch_unwind(AssertUnwindSafe(|| one(&folder, *n, *test))).is_ok();
        front::give_back();
        println!("{} {name} ({:?})", if ok { "ok    " } else { "FAILED" }, clock::now().since(began));
        !ok
    });
    let failed = failed.count();
    println!("{} of {} passed", ALL.len() - failed, ALL.len());
    let _ = std::fs::remove_dir_all(&folder);
    failed == 0
}

fn one(folder: &Path, n: usize, test: Test) {
    let form = form::open(folder, n);
    form::wait("the record to show the other app", || shows(form.theirs).then_some(()));
    test(&form);
}

fn shows(pid: u32) -> bool {
    front::now().app == Some(pid.into())
}

/// The permit by which the form is lent the front.
const TICKET: Ticket = Ticket(7);

fn lend(form: &Form) -> bool {
    front::lend(form.run.into(), TICKET, soon())
}

/// Gives the front back, and waits as long as the engine does before it asks again.
fn give_back(to: u32) {
    let from = clock::now();
    front::give_back();
    while !shows(to) {
        let took = clock::now().since(from);
        assert!(took < Duration::from_millis(100), "after {took:?} in front: {:?}", front::now());
        std::thread::park_timeout(Duration::from_millis(1));
    }
    println!("       back: {:?}", clock::now().since(from));
}

fn soon() -> Moment {
    clock::now() + LONGEST_CALL
}

fn signal(name: &str, pid: u32) {
    assert!(Command::new("kill").args([name, &pid.to_string()]).status().unwrap().success());
}

/// Whoever is in front stays there for a while, by the record and by the system.
fn stays(pid: u32) {
    let end = clock::now() + Duration::from_millis(500);
    while clock::now() < end {
        assert!(shows(pid), "{:?} came forward instead of {pid}", front::now());
        std::thread::park_timeout(Duration::from_millis(5));
    }
    assert_eq!(form::front(), Some(pid));
}

/// Does it, and says how long it took.
fn timed(name: &str, does: impl FnOnce()) -> Duration {
    let from = clock::now();
    does();
    let took = clock::now().since(from);
    println!("       {name}: {took:?}");
    took
}

fn opens_behind(form: &Form) {
    assert_eq!(form.told(), Vec::<String>::new());
    assert_ne!(form.run, form.theirs);
    stays(form.theirs);
}

fn lends(form: &Form) {
    for _ in 0..10 {
        timed("lent", || assert!(lend(form)));
        assert_eq!(form::front(), Some(form.run));
        assert_eq!(front::now().by, Who::Us(TICKET));
        assert_eq!(front::now().theirs, Some(form.theirs.into()));
        give_back(form.theirs);
        assert_eq!(form::front(), Some(form.theirs));
    }
    front::give_back();
    stays(form.theirs);
}

/// Stops the form and lends it the front. Says after how long it came, and sees that it goes back for good.
fn hangs_once(form: &Form) -> bool {
    signal("-STOP", form.run);
    let mut came = false;
    timed("lent", || came = lend(form));
    give_back(form.theirs);
    stays(form.theirs);
    signal("-CONT", form.run);
    stays(form.theirs);
    came
}

fn hangs(form: &Form) {
    stays(form.theirs);
    let came: Vec<bool> = (0..3).map(|_| hangs_once(form)).collect();
    assert_eq!(came, [true; 3]);
}

fn hangs_at_once(form: &Form) {
    let came = hangs_once(form);
    println!("       it came: {came}");
}

fn hidden(form: &Form) {
    stays(form.theirs);
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(form.run as i32).unwrap();
    println!("       hide says {}", app.hide());
    form::wait("the form to hide", || app.isHidden().then_some(()));
    timed("lent", || assert!(lend(form)));
    assert_eq!(form::front(), Some(form.run));
    form::wait("the form to show", || (!app.isHidden()).then_some(()));
    give_back(form.theirs);
    stays(form.theirs);
}

fn chosen(form: &Form) {
    assert!(lend(form));
    // As a click in the Dock does it.
    assert!(Command::new("open").args(["-a", "Finder"]).status().unwrap().success());
    let finder = form::wait("Finder in front", || form::front().filter(|f| *f != form.run));
    form::wait("the record to show Finder", || shows(finder).then_some(()));
    front::give_back();
    stays(finder);
}

fn ends(form: &Form) {
    assert!(lend(form));
    signal("-KILL", form.run);
    // macOS chooses who comes next, and the record has to show that one.
    let next = form::wait("another app in front", || form::front().filter(|f| *f != form.run));
    form::wait("the record to show it", || shows(next).then_some(()));
    println!("       next is theirs: {}", next == form.theirs);
    stays(next);
}

fn idles(form: &Form) {
    let used = || {
        let out = Command::new("ps").args(["-o", "cputime=", "-p", &std::process::id().to_string()]).output();
        let text = String::from_utf8(out.unwrap().stdout).unwrap();
        text.trim().rsplit(':').next().unwrap().parse::<f64>().unwrap()
    };
    let before = used();
    let end = clock::now() + Duration::from_secs(2);
    while clock::now() < end {
        std::thread::park_timeout(Duration::from_millis(500));
    }
    assert!((used() - before).abs() < 0.1, "it used {before} s before and {} s after 2 s", used());
    assert!(shows(form.theirs));
}
