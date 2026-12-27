//! What the Mac hands do on a real desktop, with a form behind someone else's app.
//! It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test stage -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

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
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint};
use objc2_core_graphics::{
    CGDisplayBounds, CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventType, CGMainDisplayID, CGMouseButton, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
};
use objc2_foundation::NSOperationQueue;

type Test = fn(&Form);

const ALL: [(&str, Test); 18] = [
    // First, while Finder has no window: a later test opens one.
    ("Finder without a window gets the front back", to_finder),
    ("the other way of giving it back works too", other_way),
    ("the form opens behind another app", opens_behind),
    ("the front is lent and goes back", lends),
    ("the front goes back from an app that hangs, and stays", hangs),
    ("the front stays when an app hangs as soon as it is up", hangs_at_once),
    ("a hidden app comes forward", hidden),
    ("whoever the person chose since stays in front", chosen),
    ("whoever they switch to with Command-Tab stays, though it was just ours", switched),
    ("an app that comes by itself goes back, though they just clicked in their own", clicked_in_their_own),
    ("a window of a third app is over the form again", in_order),
    ("an app that ends while it has the front", ends),
    ("the form is read, and its secret isn't", reading::reads),
    ("the form is found by its names, and by its process", reading::finds),
    ("a long list is read, rows out of view included", reading::list),
    ("an app that hangs while its list is read is told as far as it got", reading::hangs_in_list),
    ("a long run of reads leaves nothing behind", reading::leaves_nothing),
    ("it hears of the front without working for it", idles),
];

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

/// Command-Tab as a person at the keyboard does it, Command held until the switcher is there to be seen.
fn command_tab() {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let send = |key, down, flags, then| {
        let event = CGEvent::new_keyboard_event(source.as_deref(), key, down).unwrap();
        CGEvent::set_flags(Some(&event), flags);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        std::thread::park_timeout(Duration::from_millis(then));
    };
    const COMMAND: u16 = 55;
    const TAB: u16 = 48;
    send(COMMAND, true, CGEventFlags::MaskCommand, 30);
    send(TAB, true, CGEventFlags::MaskCommand, 50);
    send(TAB, false, CGEventFlags::MaskCommand, 150);
    send(COMMAND, false, CGEventFlags::empty(), 0);
}

/// They go on working in their own window, and our app comes forward by itself just then: that click didn't call it.
fn clicked_in_their_own(form: &Form) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let high = CGDisplayBounds(CGMainDisplayID()).size.height;
    // In the middle of it. The form lies just behind, at the same place.
    let at = CGPoint::new(300.0, high - 330.0);
    for _ in 0..5 {
        assert!(lend(form));
        give_back(form.theirs);
        for what in [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
            let event = CGEvent::new_mouse_event(source.as_deref(), what, at, CGMouseButton::Left);
            CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
            std::thread::park_timeout(Duration::from_millis(20));
        }
        assert!(quirks::bring_without_windows(form.run.into()));
        form::wait("the form to come", || shows(form.run).then_some(()));
        form::wait("it to go back", || shows(form.theirs).then_some(()));
        stays(form.theirs);
        assert_eq!(front::now().theirs, Some(form.theirs.into()));
        std::thread::park_timeout(Duration::from_millis(600));
    }
}

fn switched(form: &Form) {
    for _ in 0..5 {
        // It had the front from us just before, so if it comes by itself now it goes back.
        assert!(lend(form));
        give_back(form.theirs);
        assert!(quirks::bring_without_windows(form.run.into()));
        form::wait("the form to come", || shows(form.run).then_some(()));
        form::wait("it to go back", || shows(form.theirs).then_some(()));
        stays(form.theirs);

        assert!(lend(form));
        give_back(form.theirs);
        timed("switched", || {
            command_tab();
            form::wait("the form in front", || shows(form.run).then_some(()));
        });
        stays(form.run);
        assert_eq!(front::now().theirs, Some(form.run.into()));

        assert!(quirks::bring_without_windows(form.theirs.into()));
        form::wait("the other app in front", || shows(form.theirs).then_some(()));
        stays(form.theirs);
    }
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

/// Someone has two windows, and Finder one over the second or under it. All three are over the form.
fn in_order(form: &Form) {
    assert!(Command::new("open").arg(std::env::temp_dir()).status().unwrap().success());
    let finder = form::wait("Finder in front", || form::front().filter(|f| *f != form.theirs));
    assert!(quirks::bring_without_windows(form.theirs.into()));
    form::wait("the other app in front", || shows(form.theirs).then_some(()));
    signal("-USR1", form.theirs);
    let before = form::wait("four windows", || {
        let all = lying();
        let of = |pid| all.iter().filter(|w| w.1 == pid).count();
        let ready = all[0].1 == form.theirs && of(form.theirs) == 2 && of(finder) > 0;
        (ready && all.last().is_some_and(|w| w.1 == form.run)).then_some(all)
    });
    // Finder may open another one meanwhile.
    let order = || lying().into_iter().filter(|w| before.contains(w)).collect::<Vec<_>>();
    for _ in 0..5 {
        assert!(lend(form));
        give_back(form.theirs);
        let mut last = before.clone();
        timed("windows as they were", || {
            form::wait("the old order", || {
                let now = order();
                if now != last {
                    println!("       {now:?}, before {before:?}");
                    last.clone_from(&now);
                }
                (now == before).then_some(())
            })
        });
        // The next lending is another one only once this is over.
        std::thread::park_timeout(Duration::from_millis(250));
        assert_eq!(order(), before, "and it lasts");
    }
    let told = form.told_by(1);
    assert!(!told.iter().any(|t| t == "keys to Second"), "{told:?}");
    stays(form.theirs);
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
    // macOS puts the login window there, and nobody has the front until the person's app is asked for.
    form::wait("the person's app in front", || (form::front() == Some(form.theirs)).then_some(()));
    let theirs = Some(form.theirs.into());
    form::wait("the record to show it", || {
        let says = front::now();
        (says.app == theirs && says.theirs == theirs).then_some(())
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
