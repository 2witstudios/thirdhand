//! The app that was lent the front ends, and the person's comes back.

use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType, CGSize};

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
    /// The pointer is elsewhere at once.
    FindersWindowAndAway,
    FinderInTheDock,
    /// It opens over the Dock, and no app comes forward by it.
    FolderInTheDock,
    Nothing,
}

/// They click Finder just as the app that has the front is killed, a little before or after. Whatever macOS puts in its place, their
/// click is their choice. Without a click their own app is back, also if macOS puts Finder there.
pub(super) fn they_click(form: &Form) {
    assert!(Command::new("open").arg(std::env::temp_dir()).status().unwrap().success());
    let finder = form::wait("Finder in front", || form::front().filter(|f| *f != form.theirs));
    form::wait("its window", || form::lying().iter().any(|w| w.1 == finder).then_some(()));
    let mut wrong = Vec::new();
    for on in
        [On::FindersWindow, On::FindersWindowAndAway, On::FinderInTheDock, On::FolderInTheDock, On::Nothing]
    {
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
                On::FinderInTheDock => in_the_dock("AXApplicationDockItem"),
                On::FolderInTheDock => in_the_dock("AXFolderDockItem"),
                _ => form::wait("a place where Finder can be seen", || seen::seen_of(finder, &[run])),
            };
            front::prepare(run.into());
            assert!(front::lend(run.into(), TICKET, soon()));
            let hand = std::thread::spawn(move || {
                if on != On::Nothing {
                    click(at);
                }
                if on == On::FindersWindowAndAway {
                    let away = CGPoint::new(3.0, 400.0);
                    let moved =
                        CGEvent::new_mouse_event(None, CGEventType::MouseMoved, away, CGMouseButton::Left);
                    CGEvent::post(CGEventTapLocation::HIDEventTap, moved.as_deref());
                }
            });
            // The button goes down 20 ms after the pointer moved.
            std::thread::park_timeout(Duration::from_millis((20 - after).max(0) as u64));
            signal("-KILL", run);
            hand.join().unwrap();
            // Theirs is asked for only if nobody has come 1.5 s after the click on a folder.
            let waits = if on == On::FolderInTheDock { 3000 } else { 1500 };
            std::thread::park_timeout(Duration::from_millis(waits));
            let (is, record) = (form::front(), front::now());
            println!("       {on:?} clicked {after} ms after the end: {is:?} in front, {record:?}");
            let want = if matches!(on, On::Nothing | On::FolderInTheDock) { form.theirs } else { finder };
            if is != Some(want) || record.theirs != Some(want.into()) {
                wrong.push(format!("{on:?}, {after} ms: {is:?} and not {want}"));
            }
        }
    }
    assert!(wrong.is_empty(), "Finder is {finder}, theirs {}: {}", form.theirs, wrong.join("; "));
}

/// The middle of the first thing of this kind in the Dock. The first app is always Finder.
fn in_the_dock(kind: &str) -> CGPoint {
    let dock = Mac::default().find("com.apple.dock").map(|app| app.run as i32);
    let dock = dock.or_else(|| {
        let all = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
            "com.apple.dock",
        ));
        all.firstObject().map(|app| app.processIdentifier())
    });
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(dock.expect("a Dock")) };
    let inside = |el: &AXUIElement| {
        let inside = get(el, "AXChildren").unwrap().downcast::<CFArray>().unwrap();
        // SAFETY: Accessibility gives a list of elements for this.
        let inside: CFRetained<CFArray<AXUIElement>> = unsafe { CFRetained::cast_unchecked(inside) };
        inside.iter().collect::<Vec<_>>()
    };
    let says = |el: &AXUIElement| {
        get(el, "AXSubrole").and_then(|v| Some(v.downcast_ref::<CFString>()?.to_string())).unwrap_or_default()
    };
    let items = inside(&inside(&app)[0]);
    let kinds: Vec<_> = items.iter().map(|i| says(i)).collect();
    let item =
        &items[kinds.iter().position(|k| k == kind).unwrap_or_else(|| panic!("no {kind} in {kinds:?}"))];
    let (mut at, mut size) = (CGPoint::default(), CGSize::default());
    let [place, wide] =
        ["AXPosition", "AXSize"].map(|name| get(item, name).unwrap().downcast::<AXValue>().unwrap());
    // SAFETY: each is a value of that kind, and the places are ours to write to.
    unsafe {
        assert!(place.value(AXValueType::CGPoint, NonNull::from(&mut at).cast()));
        assert!(wide.value(AXValueType::CGSize, NonNull::from(&mut size).cast()));
    }
    println!("       {kind} in the Dock at {at:?}, {size:?}");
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

/// Starts it again and again as `they_click` does. Of each that doesn't come forward it writes down what its process does.
pub(super) fn comes(form: &Form) {
    let (from, mut n, mut missed) = (clock::now(), 0, 0);
    let say = |program: &str, args: &[&str]| {
        let out = Command::new(program).args(args).output().unwrap();
        println!(
            "--- {program} {args:?}\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    };
    while clock::now().since(from) < Duration::from_secs(720) {
        n += 1;
        if form::front() != Some(form.theirs) {
            assert!(quirks::bring_without_windows(form.theirs.into()));
            form::wait("their app in front", || shows(form.theirs).then_some(()));
        }
        let folder_first = n % 2 == 0;
        if folder_first {
            click(in_the_dock("AXFolderDockItem"));
            std::thread::park_timeout(Duration::from_millis(1500));
        }
        let book = folder().join(format!("comes{n}.txt"));
        let mut open = Command::new("open");
        open.args(["-n", "-g"]).arg(folder().join("Slow.app")).arg("--args").arg(&book);
        assert!(open.status().unwrap().success());
        let pid = book.with_extension("txt.pid");
        let run: u32 = form::wait("another app", || std::fs::read_to_string(&pid).ok()?.parse().ok());
        std::thread::park_timeout(Duration::from_millis(1100));
        let asks = || {
            let app = unsafe { AXUIElement::new_application(run as i32) };
            let mut out: *const CFType = null();
            unsafe {
                app.copy_attribute_value(&CFString::from_static_str("AXWindows"), NonNull::from(&mut out)).0
            }
        };
        let (ax, asked) = (asks(), clock::now());
        front::prepare(run.into());
        let came = front::lend(run.into(), TICKET, soon());
        println!(
            "LEND {n} folder {folder_first}: {came} after {:?}, Accessibility says {ax}",
            clock::now().since(asked)
        );
        if !came || ax != 0 {
            missed += 1;
            println!("MISSED {n}, process {run}: front {:?}, windows {:?}", form::in_front(), form::lying());
            let one = run.to_string();
            say("ps", &["-o", "pid,ppid,stat,etime,time,command", "-p", &one]);
            say("lsappinfo", &["info", &format!("-app"), &one]);
            say("lsappinfo", &["list"]);
            say("sample", &[&one, "1", "-mayDie"]);
            say(
                "log",
                &[
                    "show",
                    "--last",
                    "15s",
                    "--style",
                    "compact",
                    "--predicate",
                    &format!("processID == {run} OR eventMessage CONTAINS \"{run}\""),
                ],
            );
            for later in [3, 10] {
                front::give_back();
                std::thread::park_timeout(Duration::from_secs(later));
                let ax = asks();
                front::prepare(run.into());
                println!(
                    "AGAIN after {later} s more: {}, Accessibility says {ax}",
                    front::lend(run.into(), TICKET, soon())
                );
            }
        }
        front::give_back();
        signal("-KILL", run);
        std::thread::park_timeout(Duration::from_millis(400));
    }
    println!("COUNT {missed} of {n} missed");
}
