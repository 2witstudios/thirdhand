//! What the Mac hands do on a real desktop, with a form behind someone else's app.
//! It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test stage -- --ignored`.
#![allow(unused, dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod form;
mod heap;
mod reading;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use block2::RcBlock;
use form::Form;
use hands::{App, Hands, LONGEST_CALL, Moment, Role, Scope, Ticket, Trouble, View, Who};
use mac_hands::{Mac, clock, front, quirks};
use objc2::MainThreadMarker;
use objc2_app_kit::NSRunningApplication;
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
};
use objc2_foundation::NSOperationQueue;

type Test = fn(&Form);

const ALL: [(&str, Test); 1] = [("ways", in_order)];

pub(crate) fn main() {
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

/// Gives the front back as the engine does: after 0.1 s without a report it asks once more, and that is said. It
/// has to be back within what the contract gives it.
fn give_back(to: u32) {
    let from = clock::now();
    let mut again = false;
    front::give_back();
    while !shows(to) {
        let took = clock::now().since(from);
        assert!(took < Duration::from_millis(350), "after {took:?} in front: {:?}", front::now());
        if !again && took > Duration::from_millis(100) {
            again = true;
            front::give_back();
        }
        std::thread::park_timeout(Duration::from_millis(1));
    }
    println!("       back: {:?}{}", clock::now().since(from), if again { ", asked again" } else { "" });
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
    form::wait("the form to hide", || {
        // What AppKit says of an app changes only as the main thread turns, and it sleeps when nothing happens.
        // SAFETY: the block does nothing.
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&RcBlock::new(|| {})) };
        app.isHidden().then_some(())
    });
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

/// The ordinary windows on the screen, from the front to the back, and whose each is.
fn lying() -> Vec<(u32, u32)> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0).unwrap();
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    let number = |w: &CFDictionary<CFString, CFType>, key| {
        w.get(key).unwrap().downcast_ref::<CFNumber>().unwrap().as_i64().unwrap() as u32
    };
    // SAFETY: names that the system defines and never changes.
    let (layer, id, owner) = unsafe { (kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID) };
    all.iter().filter(|w| number(w, layer) == 0).map(|w| (number(&w, id), number(&w, owner))).collect()
}

/// Someone has two windows over Finder's, and Finder's is over the form.
fn in_order(form: &Form) {
    assert!(Command::new("open").arg(std::env::temp_dir()).status().unwrap().success());
    let finder = form::wait("Finder in front", || form::front().filter(|f| *f != form.theirs));
    assert!(quirks::bring_without_windows(form.theirs.into()));
    form::wait("the other app in front", || shows(form.theirs).then_some(()));
    signal("-USR1", form.theirs);
    let before = form::wait("three apps' windows", || {
        let all = lying();
        if clock::now().0.as_millis() % 1000 < 6 { println!("       {all:?} theirs {} form {} finder {finder}", form.theirs, form.run); }
        let of = |pid| all.iter().filter(|w| w.1 == pid).copied().collect::<Vec<_>>();
        let (theirs, finders) = (of(form.theirs), of(finder));
        (theirs.len() == 2 && !finders.is_empty() && all.last().is_some_and(|w| w.1 == form.run))
            .then(|| vec![theirs[0], theirs[1], finders[0], *all.last().unwrap()])
    });
    // Finder may open another one meanwhile.
    let order = || lying().into_iter().filter(|w| before.contains(w)).collect::<Vec<_>>();
    let pause = |ms| std::thread::park_timeout(Duration::from_millis(ms));
    let names = |all: &[(u32, u32)]| all.iter().map(|w| match before.iter().position(|b| b == w) {
        Some(0) => "Top", Some(1) => "Second", _ if w.1 == finder => "Finder", _ => "Form" }).collect::<Vec<_>>().join(" ");
    println!("       before {}", names(&before));
    let (top, second) = (before[0], before[1]);
    let third = before.iter().find(|w| w.1 == finder).copied().unwrap();
    use mac_hands::hunt::{activate_all, raise};
    let all_sl = |o: u32| println!("       said {}", quirks::bring(form.theirs.into(), o));
    let ways: [(&str, &dyn Fn()); 7] = [
        ("Finder, then activate all", &|| { raise(third.0, third.1); pause(150); activate_all(form.theirs); }),
        ("Finder, then SkyLight 0x100", &|| { raise(third.0, third.1); pause(150); all_sl(0x100); }),
        ("Finder, then SkyLight 0x300", &|| { raise(third.0, third.1); pause(150); all_sl(0x300); }),
        ("Finder, then SkyLight 0x000", &|| { raise(third.0, third.1); pause(150); all_sl(0); }),
        ("activate all, then Finder", &|| { activate_all(form.theirs); pause(150); raise(third.0, third.1); }),
        ("SkyLight 0x100, then Finder", &|| { all_sl(0x100); pause(150); raise(third.0, third.1); }),
        ("raise the second, then the top", &|| { raise(third.0, third.1); pause(150); raise(second.0, second.1); pause(150); raise(top.0, top.1); }),
    ];
    for (name, way) in ways {
        for _ in 0..4 {
            for w in [top, third, second, top] { raise(w.0, w.1); pause(120); }
            let start = names(&order());
            assert!(lend(form));
            pause(60);
            give_back(form.theirs);
            pause(150);
            let (back, told) = (names(&order()), form.told_by(1).len());
            way();
            let mut seen = Vec::new();
            let end = clock::now() + Duration::from_millis(400);
            while clock::now() < end {
                let now = names(&order());
                if seen.last() != Some(&now) { seen.push(now); }
                pause(2);
            }
            println!("WAY {name} | {start} | {back} | {} | keys {:?} | front {}", seen.join(" > "), &form.told_by(1)[told..], shows(form.theirs));
        }
    }
}

/// Finder, brought forward without a window of its own.
fn finder() -> u32 {
    let finder = Mac::default().find("com.apple.finder").expect("Finder");
    let windows = Mac::default().read(&finder, Scope::Whole, soon()).unwrap();
    assert!(windows.controls.is_empty(), "Finder has a window: {:?}", windows.controls);
    let run = u32::try_from(finder.run).unwrap();
    assert!(quirks::bring_without_windows(finder.run));
    form::wait("Finder in front", || (shows(run) && form::front() == Some(run)).then_some(()));
    run
}

fn to_finder(form: &Form) {
    let finder = finder();
    for _ in 0..5 {
        assert!(lend(form));
        give_back(finder);
        assert_eq!(form::front(), Some(finder));
    }
    stays(finder);
}

fn other_way(form: &Form) {
    for to in [form.theirs, finder()] {
        for _ in 0..5 {
            assert!(lend(form));
            timed("back the other way", || {
                assert!(quirks::bring_without_windows(to.into()));
                form::wait("it to be back", || (shows(to) && form::front() == Some(to)).then_some(()));
            });
            front::give_back();
        }
        stays(to);
    }
}

fn ends(form: &Form) {
    assert!(lend(form));
    signal("-KILL", form.run);
    // macOS chooses who comes next. With the login window in front, no app is.
    let next = form::wait("another app in front", || form::front().filter(|f| *f != form.run));
    let nobody = form::in_front().contains("loginwindow");
    println!("       next: {}", form::in_front().replace('\n', " "));
    form::wait("the record to show it", || {
        let says = front::now().app;
        (says == if nobody { None } else { Some(next.into()) }).then_some(())
    });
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
