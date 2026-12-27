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

use block2::RcBlock;
use form::Form;
use hands::{App, Hands, LONGEST_CALL, Moment, Role, Scope, Ticket, Trouble, View, Who};
use mac_hands::{Mac, clock, front, quirks};
use objc2::MainThreadMarker;
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSOperationQueue;

type Test = fn(&Form);

const ALL: [(&str, Test); 15] = [
    // First, while Finder has no window: a later test opens one.
    ("Finder without a window gets the front back", to_finder),
    ("the other way of giving it back works too", other_way),
    ("the form opens behind another app", opens_behind),
    ("the front is lent and goes back", lends),
    ("the front goes back from an app that hangs, and stays", hangs),
    ("the front stays when an app hangs as soon as it is up", hangs_at_once),
    ("a hidden app comes forward", hidden),
    ("whoever the person chose since stays in front", chosen),
    ("an app that ends while it has the front", ends),
    ("the form is read, and its secret isn't", reads),
    ("the form is found by its names, and by its process", finds),
    ("reading a form that hangs is over when it has to be", hung_read),
    ("a long list is read, rows out of view included", list),
    ("an app that hangs while its list is read is told as far as it got", hangs_in_list),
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

/// The form, by its process: every test has a new one, and the last may still be going.
fn found(form: &Form) -> App {
    Mac::default().find(&form.run.to_string()).expect("the form")
}

fn read(mac: &Mac, app: &App) -> View {
    let mut view = None;
    timed("read", || view = Some(mac.read(app, Scope::Whole, soon()).unwrap()));
    view.unwrap()
}

fn reads(form: &Form) {
    let (mac, app) = (Mac::default(), found(form));
    let first = read(&mac, &app);
    println!("{}", first.controls.iter().map(|c| format!("       {}\n", c.line())).collect::<String>());
    let named = |label: &str| {
        first.controls.iter().find(|c| c.label == label).unwrap_or_else(|| panic!("no {label}"))
    };
    for (label, role) in [
        ("Name", Role::Field),
        ("News", Role::Checkbox),
        ("Plan", Role::Popup),
        ("Volume", Role::Slider),
        ("Secret", Role::Field),
        ("Go", Role::Button),
    ] {
        assert_eq!(named(label).role, role, "{label}");
        assert_eq!(named(label).secure, label == "Secret", "{label}");
    }
    assert_eq!(named("Plan").value, "Free");
    assert!(named("Off").disabled && !named("Go").disabled);
    assert!(first.texts().any(|t| t == "Ready"));
    assert!(!format!("{first:?}").contains("hunter2"));
    assert!(!first.cut);
    // Now in one question, since the window is known to be small.
    assert_eq!(first.controls, read(&mac, &app).controls, "the same, with the same numbers");
}

fn finds(form: &Form) {
    let mac = Mac::default();
    for name in ["contract", "dev.purepoint.thirdhand.test.Contract"] {
        let app = mac.find(name).unwrap_or_else(|| panic!("no {name}"));
        assert_eq!((app.name.as_str(), app.running, app.installed), ("Contract", true, false));
    }
    assert!(mac.apps().iter().any(|a| a.run == u64::from(form.run)));
    assert!(mac.find("no app has this name").is_none());
    assert!(!mac.find("Calculator").expect("Calculator is installed").running);
    let gone = App { run: 99_999_999, ..found(form) };
    assert!(matches!(mac.read(&gone, Scope::Whole, soon()), Err(Trouble::Gone)));
}

fn hung_read(form: &Form) {
    let (mac, app) = (Mac::default(), found(form));
    read(&mac, &app);
    signal("-STOP", form.run);
    for ms in [100, 250, 1000] {
        let limit = Duration::from_millis(ms);
        let took = timed("read of a form that hangs", || {
            let read = mac.read(&app, Scope::Whole, clock::now() + limit);
            assert!(matches!(read, Err(Trouble::Hung)), "{read:?}");
        });
        assert!(took < limit + Duration::from_millis(100), "{took:?} of {limit:?}");
    }
    signal("-CONT", form.run);
    read(&mac, &app);
}

/// The other app has a list of 60.
fn listed(form: &Form) -> App {
    Mac::default().find(&form.theirs.to_string()).expect("the other app")
}

fn list(form: &Form) {
    let (mac, app) = (Mac::default(), listed(form));
    let first = read(&mac, &app);
    let rows: Vec<_> = first.controls.iter().filter(|c| c.role == Role::Row).collect();
    assert_eq!(rows.len(), 60, "{first:#?}");
    for (n, row) in (1..).zip(&rows) {
        // The words of the row with the secret stand by themselves or make its name; the secret does neither.
        let want = if n == 50 {
            "Person 50 · City 50".into()
        } else {
            format!("Person {n} · City {n} · Note {n}")
        };
        assert_eq!(row.label, want);
    }
    let secret: Vec<_> = first.controls.iter().filter(|c| c.role == Role::Field).collect();
    assert!(matches!(&secret[..], [c] if c.secure), "{secret:?}");
    assert!(!format!("{first:?}").contains("hunter2") && !first.cut);
    // SwiftUI makes a field out of view anew for each read, so it can't keep its number. All else does.
    let lasting = |view: &View| {
        let mut all = view.controls.clone();
        all.iter_mut().filter(|c| c.secure).for_each(|c| c.id = first.controls[0].id);
        all
    };
    assert_eq!(lasting(&first), lasting(&read(&mac, &app)), "the same list, with the same numbers");
    timed("read of what is in view", || {
        let view = mac.read(&app, Scope::Visible, soon()).unwrap();
        assert_eq!(lasting(&view), lasting(&first));
    });
}

fn hangs_in_list(form: &Form) {
    let app = listed(form);
    let limit = Duration::from_millis(600);
    let mut cut = 0;
    for after in [60, 100, 150, 200, 250] {
        // Nothing is known of it yet, so every row has to be read.
        let (mac, stop) = (Mac::default(), clock::now() + Duration::from_millis(after));
        let read = std::thread::scope(|s| {
            let read = s.spawn(|| {
                let from = clock::now();
                let read = mac.read(&app, Scope::Whole, from + limit);
                (read, clock::now().since(from))
            });
            // Looks at the clock: the end of the thread before this one cuts a plain wait short.
            form::wait("the time to stop it", || (clock::now() >= stop).then_some(()));
            signal("-STOP", form.theirs);
            read.join().unwrap()
        });
        signal("-CONT", form.theirs);
        let (read, took) = read;
        println!("       stopped after {after} ms, over after {took:?}");
        assert!(took < limit + Duration::from_millis(100), "{took:?}");
        match read {
            Ok(view) if view.cut => {
                cut += 1;
                let said = view.texts().find(|t| t.contains("too slow")).expect("it says what is missing");
                println!("       {said}");
            }
            Ok(view) => println!("       whole, {} controls", view.controls.len()),
            Err(Trouble::Hung) => println!("       hung before all that is in view was read"),
            other => panic!("{other:?}"),
        }
        form::wait("it to answer again", || Mac::default().read(&app, Scope::Visible, soon()).ok());
    }
    assert!(cut > 0, "it never hung while the rows were read");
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
