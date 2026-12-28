//! The app that was lent the front ends, and the person's comes back.

use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect, CGSize};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowBounds,
    kCGWindowLayer, kCGWindowOwnerPID,
};

use std::ptr::{NonNull, null};

use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_foundation::NSString;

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

/// What they click as the app that has the front is killed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum On {
    FindersWindow,
    FinderInTheDock,
    Nothing,
}

/// They click Finder just as the app that has the front is killed, a little before or after. Whatever macOS puts in its place, their
/// click is their choice. Without a click their own app is back, also if macOS puts Finder there.
pub(super) fn they_click(form: &Form) {
    assert!(Command::new("open").arg(std::env::temp_dir()).status().unwrap().success());
    let finder = form::wait("Finder in front", || form::front().filter(|f| *f != form.theirs));
    form::wait("its window", || form::lying().iter().any(|w| w.1 == finder).then_some(()));
    let mut wrong = Vec::new();
    for on in [On::FindersWindow, On::FinderInTheDock, On::Nothing] {
        for after in [-15_i32, 0, 15, 40, 80] {
            if form::front() != Some(form.theirs) {
                assert!(quirks::bring_without_windows(form.theirs.into()));
                form::wait("their app in front", || shows(form.theirs).then_some(()));
            }
            // Another one each time, since this one is killed.
            let book = folder().join(format!("{on:?}{after}.txt"));
            let mut open = Command::new("open");
            open.args(["-n", "-g"]).arg(folder().join("Slow.app")).arg("--args").arg(&book);
            assert!(open.status().unwrap().success());
            let pid = book.with_extension("txt.pid");
            let run: u32 = form::wait("another app", || std::fs::read_to_string(&pid).ok()?.parse().ok());
            std::thread::park_timeout(Duration::from_millis(1100));
            let at = match on {
                On::FinderInTheDock => first_in_the_dock(),
                _ => form::wait("a place where Finder can be seen", || seen_of(finder, &[run])),
            };
            front::prepare(run.into());
            assert!(front::lend(run.into(), TICKET, soon()));
            let hand = std::thread::spawn(move || {
                if on != On::Nothing {
                    click(at);
                }
            });
            // The button goes down 20 ms after the pointer moved.
            std::thread::park_timeout(Duration::from_millis((20 - after).max(0) as u64));
            signal("-KILL", run);
            hand.join().unwrap();
            std::thread::park_timeout(Duration::from_millis(1500));
            let (is, record) = (form::front(), front::now());
            println!("       {on:?} clicked {after} ms after the end: {is:?} in front, {record:?}");
            let want = if on == On::Nothing { form.theirs } else { finder };
            if is != Some(want) || record.theirs != Some(want.into()) {
                wrong.push(format!("{on:?}, {after} ms: {is:?} and not {want}"));
            }
        }
    }
    assert!(wrong.is_empty(), "Finder is {finder}, theirs {}: {}", form.theirs, wrong.join("; "));
}

/// The middle of the first thing in the Dock, which is always Finder.
fn first_in_the_dock() -> CGPoint {
    let dock = Mac::default().find("com.apple.dock").map(|app| app.run as i32);
    let dock = dock.or_else(|| {
        let all = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
            "com.apple.dock",
        ));
        all.firstObject().map(|app| app.processIdentifier())
    });
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(dock.expect("a Dock")) };
    let first = |el: &AXUIElement| {
        let inside = get(el, "AXChildren").unwrap().downcast::<CFArray>().unwrap();
        // SAFETY: Accessibility gives a list of elements for this.
        let inside: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(inside) };
        inside.get(0).unwrap()
    };
    let item = first(&first(&app));
    let (mut at, mut size) = (CGPoint::default(), CGSize::default());
    let [place, wide] =
        ["AXPosition", "AXSize"].map(|name| get(&item, name).unwrap().downcast::<AXValue>().unwrap());
    // SAFETY: each is a value of that kind, and the places are ours to write to.
    unsafe {
        assert!(place.value(AXValueType::CGPoint, NonNull::from(&mut at).cast()));
        assert!(wide.value(AXValueType::CGSize, NonNull::from(&mut size).cast()));
    }
    println!("       Finder is in the Dock at {at:?}, {size:?}");
    CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn get(el: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = null();
    // SAFETY: `out` is ours to write to, and what it is given belongs to us.
    unsafe {
        let _ = el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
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
