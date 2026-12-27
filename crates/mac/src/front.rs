//! The app in front: a record that macOS keeps up to date, never a question to an app. And the front, lent
//! to an app for a moment and given back. Why it is done this way is in `docs/mac.md`.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use block2::RcBlock;
use hands::{Front, FrontRecord, Moment, Ticket};
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSApplicationActivationPolicy, NSRunningApplication,
    NSWorkspace, NSWorkspaceActiveSpaceDidChangeNotification, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidWakeNotification,
};
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};
use objc2_foundation::{NSNotification, NSNotificationName};

use crate::{clock, quirks};

/// Programs that are in front while macOS itself asks the person something, or the screen is locked. No app
/// is in front then.
const SYSTEM: [&str; 3] =
    ["com.apple.loginwindow", "com.apple.SecurityAgent", "com.apple.UserNotificationCenter"];

/// What the person does at the keyboard and the mouse.
const TOUCHES: [CGEventType; 5] = [
    CGEventType::KeyDown,
    CGEventType::FlagsChanged,
    CGEventType::LeftMouseDown,
    CGEventType::RightMouseDown,
    CGEventType::OtherMouseDown,
];

static RECORD: Mutex<Option<FrontRecord>> = Mutex::new(None);
/// Rings whenever macOS says something about the front.
static CAME: Condvar = Condvar::new();
/// Whether the front was asked back since it was lent.
static ASKED: AtomicBool = AtomicBool::new(false);

fn record() -> MutexGuard<'static, Option<FrontRecord>> {
    RECORD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How long since the person last touched the keyboard or pressed a mouse button.
pub fn idle() -> Duration {
    let since =
        |what| CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, what);
    let least = TOUCHES.into_iter().map(since).fold(f64::INFINITY, f64::min);
    Duration::try_from_secs_f64(least).unwrap_or(Duration::MAX)
}

/// macOS says that this app is in front now.
fn note(app: Option<&NSRunningApplication>) {
    let run = app.and_then(|app| {
        let system = app.bundleIdentifier().is_some_and(|id| SYSTEM.contains(&id.to_string().as_str()));
        // An app that has just ended has no number any more.
        u64::try_from(app.processIdentifier()).ok().filter(|run| *run > 0 && !system)
    });
    let (at, idle) = (clock::now(), idle());
    let back = {
        let mut record = record();
        let record = record.get_or_insert_default();
        match run {
            Some(run) => record.came(run, at, idle),
            None => {
                record.missed(at);
                None
            }
        }
    };
    CAME.notify_all();
    if let Some(back) = back {
        ask(back);
    }
}

/// Looks at what macOS has now.
fn look() {
    note(NSWorkspace::sharedWorkspace().frontmostApplication().as_deref());
}

/// Reports may have been missed, so what was known isn't any more.
fn afresh() {
    record().get_or_insert_default().missed(clock::now());
    look();
}

fn hear(name: &NSNotificationName, then: impl Fn(&NSNotification) + 'static) {
    let block = RcBlock::new(move |n: NonNull<NSNotification>| {
        // SAFETY: macOS gives a notification that lives as long as this call.
        then(unsafe { n.as_ref() });
    });
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: no object and no queue are named. The block runs where the notification is posted, which for
    // these is the main thread, and that is where this is called.
    let heard = unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) };
    // It listens for as long as the process lives.
    std::mem::forget(heard);
}

/// Starts the record. The main thread has to go on to [`turn`], or nothing more is heard.
pub fn watch(main: MainThreadMarker) {
    // An app without a place in the Dock, and never in front itself.
    NSApplication::sharedApplication(main).setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    // SAFETY: names that AppKit defines and never changes.
    let (activated, woke, space, key) = unsafe {
        (
            NSWorkspaceDidActivateApplicationNotification,
            NSWorkspaceDidWakeNotification,
            NSWorkspaceActiveSpaceDidChangeNotification,
            NSWorkspaceApplicationKey,
        )
    };
    hear(activated, move |n| {
        let app = n.userInfo().and_then(|u| u.objectForKey(key));
        note(app.and_then(|a| a.downcast::<NSRunningApplication>().ok()).as_deref());
    });
    hear(woke, |_| afresh());
    hear(space, |_| afresh());
    // Last, so that no change falls between looking and listening.
    afresh();
}

/// Has the main thread hear what macOS says, for as long as the process lives. Nothing slow may run there:
/// the record is as late as the main thread is busy.
pub fn turn(main: MainThreadMarker) -> ! {
    loop {
        NSApplication::sharedApplication(main).run();
    }
}

/// Who is in front. That isn't always the app that gets the keys: a panel like Spotlight's has those without
/// coming forward.
pub fn now() -> Front {
    record().get_or_insert_default().front()
}

/// Whether this process is still a running app.
pub(crate) fn runs(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid).is_some_and(|a| !a.isTerminated())
}

/// Asks macOS, and not the app, to bring it forward. The answer says nothing; the report does.
fn ask(run: u64) {
    let app = i32::try_from(run).ok().and_then(NSRunningApplication::runningApplicationWithProcessIdentifier);
    if let Some(app) = app {
        app.activateWithOptions(NSApplicationActivationOptions::empty());
    }
}

/// Lends an app the front by this permit, and says whether it was seen to have it in time. Either way
/// [`give_back`] sets things right.
pub fn lend(run: u64, ticket: Ticket, until: Moment) -> bool {
    ASKED.store(false, SeqCst);
    record().get_or_insert_default().borrowing(run, ticket);
    ask(run);
    let mut record = record();
    while record.get_or_insert_default().front().app != Some(run) {
        let left = clock::left(until);
        if left.is_zero() {
            return false;
        }
        record = CAME.wait_timeout(record, left).unwrap_or_else(PoisonError::into_inner).0;
    }
    true
}

/// This app has answered a question that it was asked only just now, so it isn't hanging. If it was asked to
/// come forward before and didn't, it soon will or never.
pub(crate) fn answered(run: u64) {
    record().get_or_insert_default().answered(run, clock::now());
}

/// Asks for the app that had the front before, if any is owed it, and waits for nobody. Asked again, because
/// no report came, it sees first what is so and then takes the other way.
pub fn give_back() {
    let again = ASKED.swap(true, SeqCst);
    // Not the first time, since what macOS answers can be older than its last report.
    if again {
        look();
    }
    let back = record().get_or_insert_default().giving_back(clock::now());
    match back {
        Some(back) if again && quirks::bring_without_windows(back) => {
            clock::trace("the front: asked SkyLight")
        }
        Some(back) => ask(back),
        None => {}
    }
}
