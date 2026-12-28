//! What the Mac hands do on a real desktop, with a form behind someone else's app.
//! It opens windows and takes the front, so it runs on machines nobody is using:
//! `cargo test -p mac-hands --test stage -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod asked_back;
mod ends;
mod form;
mod heap;
mod order;
mod reading;
mod seen;
mod starts;
mod typed;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use block2::RcBlock;
use form::Form;
use hands::{App, Hands, LONGEST_CALL, Moment, Role, Scope, Ticket, Trouble, View, Who};
use mac_hands::{Mac, clock, front, quirks};
use objc2::MainThreadMarker;
use objc2_app_kit::NSRunningApplication;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGDisplayBounds, CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventType, CGMainDisplayID, CGMouseButton,
};
use objc2_foundation::NSOperationQueue;

type Test = fn(&Form);

const ALL: [(&str, Test); 34] = [
    // First, while Finder has no window: a later test opens one.
    ("Finder without a window gets the front back", to_finder),
    ("the other way of giving it back works too", other_way),
    ("the form opens behind another app", opens_behind),
    ("the front is lent and goes back", lends),
    ("the front goes back from an app that hangs, and stays", hangs),
    ("the front stays when an app hangs as soon as it is up", hangs_at_once),
    ("a key that comes while the front is lent is told", typed::told),
    ("a key is told before the end of the app it may have ended", typed::before_the_end),
    ("a hidden app comes forward", hidden),
    ("whoever the person chose since stays in front", chosen),
    ("whoever they switch to with Command-Tab stays, though it was just ours", switched),
    ("an app that comes by itself goes back, though they just clicked in their own", clicked_in_their_own),
    ("an app that macOS leaves in front is asked back again", asked_back::alone),
    ("it stays once they click in it", asked_back::they_click),
    ("another app they go to meanwhile stays", asked_back::they_switch),
    (
        "an app they click while theirs is on its way back stays, though something was done to it",
        asked_back::they_click_a_third,
    ),
    ("a window of a third app is over the form again", order::back),
    ("what they put in another order after a lending that was called off stays so", order::called_off),
    ("a window that nobody can raise doesn't hold up the others", order::one_that_nobody_raises),
    ("an app that is killed while it has the front", ends::killed),
    ("an app that quits while it has the front, and takes long to", ends::quits),
    ("Finder stays if they click it as the app that has the front is killed", ends::they_click),
    (
        "they click just after their app was asked for because the one in front has ended",
        ends::they_click_just_after,
    ),
    ("an app that takes longer than 3 s to start doesn't keep the front", starts::slow),
    ("an app that starts stays once they click in it", starts::they_click),
    ("an app that starts goes back if its window came up under their click", starts::it_comes_under_a_click),
    ("an app that starts stays once they switch to it", starts::they_switch),
    ("an app is started after the one in front was quit", starts::after_theirs_ended),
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
    std::sync::LazyLock::force(&heap::END);
    front::watch(main);
    std::thread::spawn(|| {
        let done = catch_unwind(all).unwrap_or(false);
        std::process::exit(i32::from(!done));
    });
    front::turn(main);
}

/// Where the apps for the tests are built.
fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("thirdhand-stage-{}", std::process::id()))
}

/// Runs every test on a form of its own, and says whether all passed.
fn all() -> bool {
    let folder = folder();
    std::fs::create_dir_all(&folder).unwrap();
    form::build(&folder);
    let only = std::env::var("THIRDHAND_ONLY").unwrap_or_default();
    let chosen = |name: &str| only.is_empty() || only.split('|').any(|o| name.contains(o));
    let failed = ALL.iter().enumerate().filter(|(_, (name, _))| chosen(name)).filter(|(n, (name, test))| {
        let began = clock::now();
        let ok = catch_unwind(AssertUnwindSafe(|| one(&folder, *n, *test))).is_ok();
        front::give_back();
        println!("{} {name} ({:?})", if ok { "ok    " } else { "FAILED" }, clock::now().since(began));
        !ok
    });
    let failed = failed.count();
    println!("{} of {} passed", ALL.len() - failed, ALL.len());
    heap::say_what_was_too_slow();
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
    front::prepare(form.run.into());
    front::lend(form.run.into(), TICKET, soon())
}

/// Gives the front back as the engine does: after 0.1 s without a report it asks once more, and that is said. It
/// has to be back within what the contract gives it.
fn give_back(to: u32) {
    let from = clock::now();
    front::give_back();
    let asked = clock::now().since(from);
    let mut again = None;
    while !shows(to) {
        let took = clock::now().since(from);
        assert!(
            took < Duration::from_millis(350),
            "after {took:?} in front: {:?}; the first request took {asked:?}, the second began and ended {again:?}",
            front::now()
        );
        if again.is_none() && took > Duration::from_millis(100) {
            front::give_back();
            again = Some((took, clock::now().since(from)));
        }
        std::thread::park_timeout(Duration::from_millis(1));
    }
    println!(
        "       back: {:?}{}",
        clock::now().since(from),
        if again.is_some() { ", asked again" } else { "" }
    );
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

/// Has it come forward by itself, and waits until they have the front again. It can be there for less time than lies between
/// two looks (run 52157249970), so what counts is that theirs came anew.
fn comes_and_goes_back(run: u32, theirs: u32) {
    let from = clock::now();
    assert!(quirks::bring_without_windows(run.into()));
    let back = || Some(front::now()).filter(|f| f.app == Some(theirs.into()) && f.since > from);
    let back = form::wait("it to come and go back", back);
    println!("       it came and was back after {:?}", back.since.since(from));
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

/// A click as a person at the mouse does it.
fn click(at: CGPoint) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for what in [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp] {
        let event = CGEvent::new_mouse_event(source.as_deref(), what, at, CGMouseButton::Left);
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        std::thread::park_timeout(Duration::from_millis(20));
    }
}

/// They go on working in their own window, and our app comes forward by itself just then: that click didn't call it.
fn clicked_in_their_own(form: &Form) {
    let high = CGDisplayBounds(CGMainDisplayID()).size.height;
    // In the middle of it. The form lies just behind, at the same place.
    let at = CGPoint::new(300.0, high - 330.0);
    for n in 1..=5 {
        assert!(lend(form));
        give_back(form.theirs);
        // Whoever has the front again can still lie under the form for a moment.
        form.theirs_over_it("the front was back");
        click(at);
        // Written down before it comes, so that a click that went to the form is known as one.
        let clicks = |which| form.told_by(which).iter().filter(|t| *t == "click").count();
        form::wait("the click", || (clicks(0) + clicks(1) == n).then_some(()));
        assert_eq!([clicks(0), clicks(1)], [0, n], "the form, and their window, were clicked so often");
        comes_and_goes_back(form.run, form.theirs);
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
        comes_and_goes_back(form.run, form.theirs);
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
