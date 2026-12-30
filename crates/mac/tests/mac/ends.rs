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

/// Their own app ends while an agent wants the front, and they go on typing, as into Spotlight. macOS 15 puts nobody there, so Finder is asked for,
/// and only once their hands are still. Then the front can be lent.
pub(super) fn their_own(form: &Form) {
    let mac = Mac::default();
    signal("-KILL", form.theirs);
    form::wait("their app to be gone", || (!shows(form.theirs)).then_some(()));
    std::thread::park_timeout(Duration::from_millis(300));
    if let Some(app) = front::now().app {
        return println!("       macOS put {app} there itself, so there is nobody to ask for");
    }
    let mut last = clock::now();
    for _ in 0..8 {
        last = typed::letter(0);
        while clock::now().since(last) < Duration::from_millis(400) {
            let front = mac.person().front;
            assert_eq!(front.app, None, "it came while they typed");
            std::thread::park_timeout(Duration::from_millis(20));
        }
    }
    let finder = form::wait("Finder in front", || mac.person().front.app);
    let after = clock::now().since(last);
    println!("       process {finder} came {after:.0?} after their last key: {}", form::in_front());
    assert!(form::in_front().contains("Finder"), "another app came");
    assert!(after >= Duration::from_millis(1400), "it was asked for too soon");
    assert!(lend(form), "the front isn't lent");
    give_back(u32::try_from(finder).unwrap());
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

/// One that a test has started. It is gone after it, also if the test fails: else the next ones find an app that runs already.
struct Started(u32);

impl Drop for Started {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .args(["-KILL", &self.0.to_string()])
            .stderr(std::process::Stdio::null())
            .status();
    }
}

/// Seen once in 200 lendings (run 52321195628), and nobody knows why. So what the app is doing and what macOS wrote about it are kept
/// with the run, and the test fails.
fn stuck(run: u32, how: &str) -> ! {
    let one = run.to_string();
    let about = format!("processID == {run} OR eventMessage CONTAINS \"{run}\"");
    let asks: [&[&str]; 4] = [
        &["ps", "-o", "pid,stat,etime,time", "-p", &one],
        &["lsappinfo", "info", "-app", &one],
        &["sample", &one, "1", "-mayDie"],
        &["log", "show", "--last", "20s", "--style", "compact", "--predicate", &about],
    ];
    let mut all = format!("Slow, {run}, {how}\n");
    for ask in asks {
        // None of them may hold up the rest.
        let out = Command::new("perl").args(["-e", "alarm 30; exec @ARGV"]).args(ask).output().unwrap();
        all += &format!("--- {ask:?}\n{}", String::from_utf8_lossy(&out.stdout));
    }
    let to = std::env::var("RUNNER_TEMP").map_or_else(|_| std::env::temp_dir(), PathBuf::from);
    std::fs::write(to.join("stuck.txt"), all).unwrap();
    panic!("Slow, {run}, {how}");
}

/// They click Finder just as the app that has the front is killed, a little before or after. Whatever macOS puts in its place, their
/// click is their choice. Without a click their own app is back, also if macOS puts Finder there.
///
/// A folder in the Dock brings nobody forward. If macOS puts Finder there just then, it is taken for what they clicked and stays: a known
/// limit (macOS 15, runs 52279385504 and 52631456091). So who macOS put there is looked at, and only then is Finder right for a folder.
/// Once `called.rs` asks what was clicked in the Dock, that goes from here in the same commit: their own app is right there too then.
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
            let _gone = Started(run);
            std::thread::park_timeout(Duration::from_millis(1100));
            let at = match on {
                On::FinderInTheDock => in_the_dock("AXApplicationDockItem"),
                On::FolderInTheDock => in_the_dock("AXFolderDockItem"),
                _ => form::wait("a place where Finder can be seen", || seen::seen_of(finder, &[run])),
            };
            // SAFETY: takes any number.
            let app = unsafe { AXUIElement::new_application(run as i32) };
            if get(&app, "AXWindows").is_none() {
                stuck(run, "doesn't answer, and nothing was lent yet");
            }
            front::prepare(run.into());
            if !front::lend(run.into(), TICKET, soon()) {
                stuck(run, "answered before it was lent the front, and didn't come forward");
            }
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
            // Until 1 s, since after 1.5 s the hands ask for theirs. One that is there for a few ms only can be missed.
            let until = clock::now() + Duration::from_secs(1);
            let came = loop {
                match form::front().filter(|app| *app != run) {
                    None if clock::now() < until => std::thread::park_timeout(Duration::from_millis(2)),
                    app => break app,
                }
            };
            let macos = match came {
                Some(app) if app == finder => "Finder",
                Some(app) if app == form.theirs => "theirs",
                Some(_) => "another app",
                None => "nobody within 1 s",
            };
            hand.join().unwrap();
            // Theirs is asked for only if nobody has come 1.5 s after the click on a folder.
            let waits = if on == On::FolderInTheDock { 3000 } else { 1500 };
            std::thread::park_timeout(Duration::from_millis(waits));
            let (is, record) = (form::front(), front::now());
            println!(
                "       {on:?} clicked {after} ms after the end: first seen {macos}, then {is:?} in front, {record:?}"
            );
            let want = match on {
                On::Nothing => form.theirs,
                On::FolderInTheDock if came == Some(finder) => {
                    println!(
                        "       KNOWN LIMIT: macOS put Finder there, and it is taken for what they clicked"
                    );
                    finder
                }
                On::FolderInTheDock => form.theirs,
                _ => finder,
            };
            if is != Some(want) || record.theirs != Some(want.into()) {
                wrong.push(format!("{on:?}, {after} ms: {is:?} and not {want}, first seen {macos}"));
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
