//! The app that was lent the front ends, and the person's comes back.

use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType, CGSize};

use std::ptr::{NonNull, null};

use objc2_app_kit::NSApplicationActivationOptions;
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
    /// Their own window, where it lies over the others.
    TheirOwn,
    Nothing,
}

/// One that a test has started. It is gone after it, also if the test fails: else the next ones find an app that runs already.
pub(super) struct Started(u32);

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

/// When the button goes down: so many milliseconds after the app was killed, or after the hands know that it has ended. They ask for theirs
/// about 3 ms after that, and it is there 6 to 30 ms later (macOS 15, run 52372072607).
#[derive(Clone, Copy, Debug)]
enum When {
    After(i64),
    Told(u64),
}

/// How often each is done. More when it is measured.
pub(super) fn times(usual: usize) -> usize {
    std::env::var("THIRDHAND_TIMES").map_or(usual, |n| n.parse().unwrap())
}

pub(super) fn mouse(what: CGEventType, at: CGPoint) {
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let event = CGEvent::new_mouse_event(source.as_deref(), what, at, CGMouseButton::Left);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
}

/// Exactly then: a thread that sleeps can wake some milliseconds late.
fn until(end: Moment) {
    std::thread::park_timeout(clock::left(end).saturating_sub(Duration::from_millis(3)));
    while !clock::left(end).is_zero() {
        std::hint::spin_loop();
    }
}

/// Has Finder open a window, and gives its process.
fn finder(form: &Form) -> u32 {
    assert!(Command::new("open").arg(std::env::temp_dir()).status().unwrap().success());
    let finder = form::wait("Finder in front", || form::front().filter(|f| *f != form.theirs));
    form::wait("its window", || form::lying().iter().any(|w| w.1 == finder).then_some(()));
    finder
}

/// Starts one more app behind the others. It is over with what is given back.
pub(super) fn another(how: &[&str]) -> (u32, Started) {
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let book = folder().join(format!("another{n}.txt"));
    let mut open = Command::new("open");
    open.args(["-n", "-g"]).arg(folder().join("Slow.app")).arg("--args").arg(&book).args(how);
    assert!(open.status().unwrap().success());
    let pid = book.with_extension("txt.pid");
    let run = form::wait("another app", || std::fs::read_to_string(&pid).ok()?.parse().ok());
    (run, Started(run))
}

/// An app of its own is lent the front and killed there, and they click just then. Says what is wrong, if it isn't as they wanted.
fn one(form: &Form, finder: u32, on: On, when: When) -> Option<String> {
    // Theirs can lie over it since the last one.
    if seen::seen_of(finder, &[]).is_none() {
        order::bring(finder, NSApplicationActivationOptions::empty());
        form::wait("Finder in front again", || shows(finder).then_some(()));
    }
    if form::front() != Some(form.theirs) {
        assert!(quirks::bring_without_windows(form.theirs.into()));
        form::wait("their app in front", || shows(form.theirs).then_some(()));
    }
    // Else it opens right over theirs, and no place is left to click.
    let (run, _gone) = another(if on == On::TheirOwn { &["aside"] } else { &[] });
    std::thread::park_timeout(Duration::from_millis(1100));
    let place = |of| form::wait("a place where it can be seen", || seen::seen_of(of, &[run]));
    let at = match on {
        On::FinderInTheDock => in_the_dock("AXApplicationDockItem"),
        On::FolderInTheDock => in_the_dock("AXFolderDockItem"),
        On::TheirOwn => {
            // It was brought to the front without its windows.
            order::bring(form.theirs, NSApplicationActivationOptions::ActivateAllWindows);
            // Finder's window is under it there, and it isn't what they mean.
            form::wait("their window over Finder's", || seen::seen_over(form.theirs, Some(finder), &[run]))
        }
        _ => place(finder),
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
    if on != On::Nothing {
        mouse(CGEventType::MouseMoved, at);
    }
    let kills = clock::now() + Duration::from_millis(50);
    let hand = std::thread::spawn(move || {
        match when {
            When::After(ms) => {
                until(Moment(kills.0 + Duration::from_millis((ms + 50) as u64) - Duration::from_millis(50)))
            }
            When::Told(ms) => {
                while front::now().app == Some(run.into()) {}
                until(clock::now() + Duration::from_millis(ms));
            }
        }
        let (down, mut under) = (clock::now(), None);
        if on != On::Nothing {
            mouse(CGEventType::LeftMouseDown, at);
            under = seen::lying().and_then(|all| all.iter().find(|(_, r)| seen::holds(r, &at)).map(|w| w.0));
            std::thread::park_timeout(Duration::from_millis(20));
            mouse(CGEventType::LeftMouseUp, at);
        }
        if on == On::FindersWindowAndAway {
            mouse(CGEventType::MouseMoved, CGPoint::new(3.0, 400.0));
        }
        (down, under)
    });
    until(kills);
    end_now(run);
    let killed = clock::now();
    let (down, under) = hand.join().unwrap();
    // Theirs is asked for only if nobody has come 1.5 s after the click on a folder.
    let waits = if on == On::FolderInTheDock { 3000 } else { 1500 };
    std::thread::park_timeout(Duration::from_millis(waits));
    let (is, record) = (form::front(), front::now());
    let late = down.since(killed).as_secs_f64() - killed.since(down).as_secs_f64();
    println!(
        "       {on:?}, {when:?}: the button down {:.1} ms after the end, {is:?} in front, {record:?}",
        late * 1000.0
    );
    let theirs = matches!(on, On::Nothing | On::FolderInTheDock | On::TheirOwn);
    let want = if theirs { form.theirs } else { finder };
    (is != Some(want) || record.theirs != Some(want.into())).then(|| {
        format!("{on:?}, {when:?}: {is:?} and not {want}, and the window they clicked was of {under:?}")
    })
}

/// They click Finder just as the app that has the front is killed, a little before or after. Whatever macOS puts in its place, their
/// click is their choice. Without a click their own app is back, also if macOS puts Finder there.
pub(super) fn they_click(form: &Form) {
    let finder = finder(form);
    let mut wrong = Vec::new();
    for on in
        [On::FindersWindow, On::FindersWindowAndAway, On::FinderInTheDock, On::FolderInTheDock, On::Nothing]
    {
        for after in [-15, 0, 20, 40, 80] {
            wrong.extend(one(form, finder, on, When::After(after)));
        }
    }
    assert!(wrong.is_empty(), "Finder is {finder}, theirs {}: {}", form.theirs, wrong.join("; "));
}

/// The same just after their app was asked for, and before it is there: it came over what they clicked then (macOS 15, run
/// 52338058241). A click in their own window isn't taken for one on Finder that lies under it.
pub(super) fn they_click_just_after(form: &Form) {
    let finder = finder(form);
    let mut wrong = Vec::new();
    for n in 0..times(4) {
        for on in [On::FindersWindow, On::TheirOwn] {
            wrong.extend(one(form, finder, on, When::Told([4, 6, 9, 13][n % 4])));
        }
        // More of those with which it was seen, and of later ones, when it is measured.
        if times(0) > 0 {
            wrong.extend(
                [20, 80]
                    .map(|ms| one(form, finder, On::FindersWindow, When::After(ms)))
                    .into_iter()
                    .flatten(),
            );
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

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

/// Whether there is a process with this number.
fn there(pid: i32) -> bool {
    // SAFETY: signal 0 is sent to nobody; it only says whether it could be.
    unsafe { kill(pid, 0) == 0 }
}

/// Kills one that a test has started, without the time that a program for it takes.
fn end_now(pid: u32) {
    // SAFETY: sends a signal to the process that the test has started, and that still runs.
    assert_eq!(unsafe { kill(pid as i32, 9) }, 0);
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
