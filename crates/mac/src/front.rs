//! The app in front: a record that macOS keeps up to date, never a question to an app. And the front, lent
//! to an app for a moment and given back. Why it is done this way is in `docs/mac.md`.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use block2::RcBlock;
use engine::hands::{Moment, Ticket};
use engine::record::{Front, FrontRecord, SETTLES, STARTS, Who};
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSApplicationActivationPolicy, NSRunningApplication,
    NSWorkspace, NSWorkspaceActiveSpaceDidChangeNotification, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidLaunchApplicationNotification,
    NSWorkspaceDidTerminateApplicationNotification, NSWorkspaceDidWakeNotification,
};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventSource, CGEventSourceStateID, CGEventType};
use objc2_foundation::{NSNotification, NSNotificationName};

use crate::ax::El;
use crate::{clock, ears, lock, quirks, switcher, windows};

/// Programs that are in front while macOS itself asks the person something, or the screen is locked. No app
/// is in front then.
const SYSTEM: [&str; 3] =
    ["com.apple.loginwindow", "com.apple.SecurityAgent", "com.apple.UserNotificationCenter"];

/// Asks the person whether a downloaded app may run, and takes the keyboard without being reported in front.
const ASKS_UNSEEN: &str = "com.apple.CoreServicesUIAgent";

/// What the person does at the keyboard and the mouse, the buttons last.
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

/// Which program of [`SYSTEM`] is in front, if one is, by macOS's last report. macOS can be asked for the app in front only
/// on the main thread: elsewhere it gave an old answer for more than 10 s (run 52132010935).
static ASKING: Mutex<Option<&str>> = Mutex::new(None);

/// The app that lost the front last, and when.
struct Last(Mutex<Option<(u64, Moment)>>);
static LAST: Last = Last(Mutex::new(None));

impl Last {
    fn with(&self, app: Option<u64>, at: Moment) {
        if let Some(app) = app {
            *lock(&self.0) = Some((app, at));
        }
    }
}

/// An app that is being opened behind the others: the name the system has for it, the permit, and when that was asked.
static OPENING: Mutex<Option<(String, Ticket, Moment)>> = Mutex::new(None);

fn record() -> MutexGuard<'static, Option<FrontRecord>> {
    RECORD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How long since the person last did any of these.
fn since_any(kinds: &[CGEventType]) -> Duration {
    let since =
        |what| CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, what);
    let least = kinds.iter().copied().map(since).fold(f64::INFINITY, f64::min);
    Duration::try_from_secs_f64(least).unwrap_or(Duration::MAX)
}

/// How long since the person last touched the keyboard or pressed a mouse button.
pub fn idle() -> Duration {
    since_any(&TOUCHES)
}

/// Where the pointer was when it was last looked at, and since when it is known to be there.
static POINTER: Mutex<Option<(CGPoint, Moment)>> = Mutex::new(None);

/// Where the pointer is.
pub(crate) fn pointer() -> CGPoint {
    CGEvent::location(CGEvent::new(None).as_deref())
}

/// How long the person's hands have been still for certain, their pointer too: a hand on its way to a click would
/// land in the app that comes forward. macOS counts movement late, so where the pointer is counts as well.
pub(crate) fn still() -> Duration {
    let said =
        since_any(&[CGEventType::MouseMoved, CGEventType::LeftMouseDragged, CGEventType::RightMouseDragged]);
    let scrolled = since_any(&[CGEventType::ScrollWheel]);
    let seen = seen_still(&mut lock(&POINTER), pointer(), clock::now());
    seen.max(said.saturating_sub(quirks::COUNTS_LATE)).min(scrolled).min(idle())
}

/// How long the pointer was seen where it is now.
fn seen_still(was: &mut Option<(CGPoint, Moment)>, is: CGPoint, now: Moment) -> Duration {
    match was {
        Some((at, since)) if *at == is => now.since(*since),
        _ => {
            *was = Some((is, now));
            Duration::ZERO
        }
    }
}

/// How long since the person last pressed a mouse button. No key counts as their calling an app: thirdhand listens to
/// none, so it can't tell which one it was. The app switcher does, by its window ([`switcher`]).
pub(crate) fn since_click() -> Duration {
    since_any(&TOUCHES[2..])
}

/// macOS says that this app is in front now.
fn note(app: Option<&NSRunningApplication>) {
    let key = app.and_then(|a| a.bundleIdentifier()).map(|id| id.to_string());
    let system = SYSTEM.into_iter().find(|name| key.as_deref() == Some(name));
    *lock(&ASKING) = system;
    let run = app.and_then(|app| {
        // An app that has just ended has no number any more.
        u64::try_from(app.processIdentifier()).ok().filter(|run| *run > 0 && system.is_none())
    });
    let at = clock::now();
    let called = if run.is_some() && switcher::is_up() { Duration::ZERO } else { since_click() };
    let back = {
        let mut record = record();
        let record = record.get_or_insert_default();
        let was = record.front().app.filter(|was| Some(*was) != run);
        LAST.with(was, at);
        // Its end may be told only after this, and the record has to know first.
        if let Some(was) = was.filter(|was| i32::try_from(*was).is_ok_and(|pid| !runs(pid))) {
            record.ended(was, at);
        }
        match run {
            Some(run) => {
                if let Some((ticket, asked)) = key.and_then(|key| opened(&key)) {
                    record.behind(run, ticket, asked + STARTS);
                }
                record.came(run, at, called)
            }
            None if system.is_some() => {
                record.system(at);
                None
            }
            None => {
                record.missed(at);
                None
            }
        }
    };
    CAME.notify_all();
    let front = now();
    if let (Who::Us(_), Some(theirs)) = (front.by, front.app.filter(|_| front.app == front.theirs)) {
        windows::put_back(i32::try_from(theirs).unwrap_or_default());
    }
    if let Some(back) = back {
        ask(back);
    }
}

/// The permit this app was opened by, and when, if we did that. Said once.
fn opened(key: &str) -> Option<(Ticket, Moment)> {
    let (_, ticket, asked) = lock(&OPENING).take_if(|(name, ..)| name == key)?;
    Some((ticket, asked))
}

/// This app is about to be started, or to open a file, behind the others. If it comes forward by that, the front goes
/// back. One that isn't running has no number yet, so it is known by its name.
pub(crate) fn opening(key: &str, run: u64, ticket: Ticket) {
    switcher::before();
    let now = clock::now();
    if run > 0 {
        record().get_or_insert_default().behind(run, ticket, now + STARTS);
    } else {
        *lock(&OPENING) = Some((key.to_owned(), ticket, now));
    }
}

/// Something is about to be done to this app from behind, which can make it come forward.
pub(crate) fn behind(run: u64, ticket: Ticket) {
    switcher::before();
    record().get_or_insert_default().behind(run, ticket, clock::now() + SETTLES);
}

/// macOS says that this app has ended. macOS 15 says just before that the login window is in front, and puts no other app
/// there; macOS 26 puts the one from before there (`docs/mac.md`). So if the front was only lent to this one, the person's
/// app is asked for.
fn gone(pid: i32) {
    if let Ok(run) = u64::try_from(pid) {
        let at = clock::now();
        let had = lock(&LAST.0).is_some_and(|(app, lost)| app == run && at.since(lost) < SETTLES);
        let back = {
            let mut record = record();
            let record = record.get_or_insert_default();
            let was = record.front();
            record.ended(run, at);
            let nobody = record.front().app.is_none() && (had || was.app == Some(run));
            record.front().theirs.filter(|_| nobody)
        };
        CAME.notify_all();
        back.into_iter().for_each(ask);
    }
    ears::quit(pid);
}

/// Looks at what macOS has now. Only on the main thread.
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
    let (activated, launched, ended, woke, space, key) = unsafe {
        (
            NSWorkspaceDidActivateApplicationNotification,
            NSWorkspaceDidLaunchApplicationNotification,
            NSWorkspaceDidTerminateApplicationNotification,
            NSWorkspaceDidWakeNotification,
            NSWorkspaceActiveSpaceDidChangeNotification,
            NSWorkspaceApplicationKey,
        )
    };
    hear(activated, move |n| {
        let app = n.userInfo().and_then(|u| u.objectForKey(key));
        note(app.and_then(|a| a.downcast::<NSRunningApplication>().ok()).as_deref());
    });
    hear(ended, move |n| {
        let app = n.userInfo().and_then(|u| u.objectForKey(key));
        if let Some(app) = app.and_then(|a| a.downcast::<NSRunningApplication>().ok()) {
            gone(app.processIdentifier());
        }
    });
    // Someone may be waiting for an app to be there.
    hear(launched, |_| ears::ring());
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

/// Whether this process has the front.
pub(crate) fn has(pid: i32) -> bool {
    now().app.is_some_and(|run| i32::try_from(run) == Ok(pid))
}

/// When this app lost the front, if it is behind now. Known only of the last one that did.
pub(crate) fn lost_by(run: u64) -> Option<Moment> {
    let last = *lock(&LAST.0);
    last.filter(|(app, _)| *app == run && now().app != Some(run)).map(|(_, at)| at)
}

/// Why no app can come forward now, if none can: macOS is asking something, or the screen is locked.
pub(crate) fn nobody_can_come(until: Moment) -> Option<&'static str> {
    const ASKS: &str =
        "macOS is asking the person something, and nothing can come forward until they answer. Tell them.";
    match *lock(&ASKING) {
        Some("com.apple.loginwindow") => return Some("the screen is locked, and nothing can come forward"),
        Some(_) => return Some(ASKS),
        None => {}
    }
    let typed = El::typed_into(until).and_then(NSRunningApplication::runningApplicationWithProcessIdentifier);
    let asks = typed?.bundleIdentifier().is_some_and(|key| key.to_string() == ASKS_UNSEEN);
    asks.then_some(ASKS)
}

/// Whether this process is still a running app.
pub(crate) fn runs(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid).is_some_and(|a| !a.isTerminated())
}

/// Has macOS put all windows of the app in front on top, in the order they have, and leave the keys where they are.
pub(crate) fn raise_all(pid: i32) {
    if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
        app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows);
    }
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
    if let Ok(pid) = i32::try_from(run) {
        windows::remember(pid);
    }
    switcher::before();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_is_still_from_when_it_was_first_seen_there() {
        let (mut was, at) = (None, |ms| Moment(Duration::from_millis(ms)));
        let mut look = |x, ms| seen_still(&mut was, CGPoint::new(x, 0.0), at(ms)).as_millis();
        assert_eq!([look(1.0, 100), look(1.0, 400), look(2.0, 500), look(2.0, 1200)], [0, 300, 0, 700]);
    }
}
