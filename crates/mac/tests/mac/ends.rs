//! The app that was lent the front ends, and the person's comes back.

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowBounds,
    kCGWindowLayer, kCGWindowOwnerPID,
};

use super::*;

/// At once, as in a crash.
pub(super) fn killed(form: &Form) {
    goes(form, |form| signal("-KILL", form.run));
}

/// As by its menu. Its process stays 0.3 s longer, so AppKit can have lost it while it is still there.
pub(super) fn quits(form: &Form) {
    goes(form, |form| {
        let run = i32::try_from(form.run).unwrap();
        assert!(NSRunningApplication::runningApplicationWithProcessIdentifier(run).unwrap().terminate());
    });
}

/// They click Finder's window just as the app that has the front is killed, a little before or after. Whatever macOS puts in its
/// place, their click is their choice.
pub(super) fn they_click(form: &Form) {
    assert!(Command::new("open").arg(std::env::temp_dir()).status().unwrap().success());
    let finder = form::wait("Finder in front", || form::front().filter(|f| *f != form.theirs));
    form::wait("its window", || form::lying().iter().any(|w| w.1 == finder).then_some(()));
    for after in [-15_i32, 0, 15, 40, 80] {
        if form::front() != Some(form.theirs) {
            assert!(quirks::bring_without_windows(form.theirs.into()));
            form::wait("their app in front", || shows(form.theirs).then_some(()));
        }
        // Another one each time, since this one is killed.
        let other = folder().join("Slow.app");
        let book = folder().join(format!("click{after}.txt"));
        assert!(
            Command::new("open")
                .args(["-n", "-g"])
                .arg(other)
                .arg("--args")
                .arg(&book)
                .status()
                .unwrap()
                .success()
        );
        let run: u32 = form::wait("another app", || {
            std::fs::read_to_string(book.with_extension("txt.pid")).ok()?.parse().ok()
        });
        std::thread::park_timeout(Duration::from_millis(700));
        let at = form::wait("a place where Finder can be seen", || seen_of(finder, &[run]));
        front::prepare(run.into());
        assert!(front::lend(run.into(), TICKET, soon()));
        let hand = std::thread::spawn(move || click(at));
        // The button goes down 20 ms after the pointer moved.
        std::thread::park_timeout(Duration::from_millis((20 - after).max(0) as u64));
        signal("-KILL", run);
        hand.join().unwrap();
        std::thread::park_timeout(Duration::from_millis((after - 20).max(0) as u64));
        form::wait("Finder in front", || (form::front() == Some(finder)).then_some(()));
        (0..4).for_each(|_| stays(finder));
        println!("       clicked {after} ms after the end: {:?}", front::now());
        assert_eq!(front::now().theirs, Some(finder.into()));
    }
}

/// Whether there is a process with this number.
fn there(pid: i32) -> bool {
    unsafe extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    // SAFETY: signal 0 is sent to nobody; it only says whether it could be.
    unsafe { kill(pid, 0) == 0 }
}

fn goes(form: &Form, end: impl Fn(&Form)) {
    assert!(lend(form));
    let run = i32::try_from(form.run).unwrap();
    let (from, mut app, mut lost, mut gone) = (clock::now(), front::now().app, None, None);
    end(form);
    form::wait("the process to end", || {
        let now = clock::now().since(from);
        let has = NSRunningApplication::runningApplicationWithProcessIdentifier(run);
        if lost.is_none() && has.is_none_or(|a| a.isTerminated()) {
            lost = Some(now);
        }
        if gone.is_none() && !there(run) {
            gone = Some(now);
        }
        let front = front::now().app;
        if front != app {
            println!("       in front after {now:.0?}: {front:?}, theirs is {}", form.theirs);
            app = front;
        }
        (lost.is_some() && gone.is_some()).then_some(())
    });
    println!(
        "       AppKit lost it after {:.0?}, its process ended after {:.0?}",
        lost.unwrap(),
        gone.unwrap()
    );
    // macOS 15 puts the login window there and macOS 26 another app, until the person's is asked for.
    let theirs = Some(form.theirs.into());
    form::wait("the person's app in front", || (form::front() == Some(form.theirs)).then_some(()));
    form::wait("the record to show it", || {
        let says = front::now();
        (says.app == theirs && says.theirs == theirs).then_some(())
    });
    stays(form.theirs);
}

/// A place on the screen where a window of this app is on top, but not where one of the others has its window.
fn seen_of(pid: u32, others: &[u32]) -> Option<CGPoint> {
    let all = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0)?;
    // SAFETY: it is a list of such dictionaries, as its documentation says.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> = unsafe { CFRetained::cast_unchecked(all) };
    // SAFETY: names that the system defines and never changes.
    let (layer, owner, bounds) = unsafe { (kCGWindowLayer, kCGWindowOwnerPID, kCGWindowBounds) };
    let windows = all.iter().filter_map(|w| {
        let number = |key| w.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
        let mut at = CGRect::default();
        let found = w.get(bounds)?;
        // SAFETY: a dictionary that the system made of a rectangle, and a place of ours to write to.
        let known = unsafe { CGRectMakeWithDictionaryRepresentation(found.downcast_ref(), &raw mut at) };
        (known && number(layer)? == 0).then_some((number(owner)? as u32, at))
    });
    let windows: Vec<_> = windows.collect();
    let holds = |r: &CGRect, p: &CGPoint| {
        let (x, y) = (p.x - r.origin.x, p.y - r.origin.y);
        x > 4.0 && y > 4.0 && x < r.size.width - 4.0 && y < r.size.height - 4.0
    };
    let mut places = (0..40)
        .flat_map(|y| (0..60).map(move |x| CGPoint::new(f64::from(x) * 20.0, 700.0 - f64::from(y) * 15.0)));
    places.find(|p| {
        windows.iter().find(|(_, r)| holds(r, p)).is_some_and(|w| w.0 == pid)
            && !windows.iter().any(|(of, r)| others.contains(of) && holds(r, p))
    })
}
