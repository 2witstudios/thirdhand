//! The app in front: a record that macOS keeps up to date, never a question to an app. And the front, lent
//! to an app for a moment and given back. Why it is done this way is in `docs/mac.md`.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError, mpsc};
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
use objc2_foundation::{NSNotification, NSNotificationName, NSOperationQueue};

use crate::ax::El;
use crate::opening::Openings;
use crate::{apps, called, clock, ears, lock, quirks, touch, typed, windows};

pub mod back;

/// Programs that are in front while macOS itself asks the person something, or the screen is locked. No app
/// is in front then. The login window is also named when the app in front has ended and no other came.
const SYSTEM: [&str; 3] =
    ["com.apple.loginwindow", "com.apple.SecurityAgent", "com.apple.UserNotificationCenter"];

/// Asks the person whether a downloaded app may run, and takes the keyboard without being reported in front.
const ASKS_UNSEEN: &str = "com.apple.CoreServicesUIAgent";

static RECORD: Mutex<Option<FrontRecord>> = Mutex::new(None);
/// Rings whenever macOS says something about the front.
static CAME: Condvar = Condvar::new();
/// How often the front was lent.
static LENT: AtomicUsize = AtomicUsize::new(0);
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

static OPENING: Mutex<Openings> = Mutex::new(Openings::new());

fn record() -> MutexGuard<'static, Option<FrontRecord>> {
    RECORD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// macOS says that this app is in front now.
fn note(app: Option<&NSRunningApplication>) {
    let began = clock::now();
    let key = app.and_then(|a| a.bundleIdentifier()).map(|id| id.to_string());
    let named = clock::now().since(began);
    let system = SYSTEM.into_iter().find(|name| key.as_deref() == Some(name));
    *lock(&ASKING) = system;
    let run = app.and_then(|app| {
        // An app that has just ended has no number any more.
        u64::try_from(app.processIdentifier()).ok().filter(|run| *run > 0 && system.is_none())
    });
    let at = clock::now();
    // Before the record is taken, which others wait for. Looking closer takes a moment, and not for one we just asked for.
    let expected = lock(&EXPECTED).take_if(|(app, _)| Some(*app) == run);
    let asked = expected.map(|(_, asked)| asked).filter(|asked| at.since(*asked) < SETTLES);
    let called = match run {
        Some(run) if asked.is_none() => called::since(run),
        _ => touch::since_click(),
    };
    let ended;
    let back = {
        let mut record = record();
        let record = record.get_or_insert_default();
        let was = record.front().app.filter(|was| Some(*was) != run);
        LAST.with(was, at);
        // Its end may be told only after this, and the record has to know first.
        ended = was.filter(|was| i32::try_from(*was).is_ok_and(|pid| !has_app(pid)));
        if let Some(was) = ended {
            record.ended(was, at);
        }
        match run {
            Some(run) => {
                let ours = key.and_then(|key| lock(&OPENING).came(&key, at));
                if let Some((ticket, until)) = ours {
                    record.behind(run, ticket, until);
                }
                let back = record.came(run, at, called);
                let by = record.front().by;
                clock::trace(&format!(
                    "process {run} came, called {called:.0?} ago, by {by:?}, so back to {back:?}"
                ));
                // They have called it.
                if let Some((ticket, _)) = ours.filter(|_| record.front().theirs == Some(run)) {
                    lock(&OPENING).over(ticket);
                }
                back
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
    let recorded = clock::now().since(began);
    CAME.notify_all();
    let front = now();
    if let Some(ended) = ended {
        back::put_there_after(ended, front);
    }
    typed::by_front(front, asked.unwrap_or(at));
    if let Some(theirs) = front.app.filter(|_| front.app == front.theirs) {
        match front.by {
            Who::Us(_) => windows::put_back(i32::try_from(theirs).unwrap_or_default()),
            // The windows are theirs to order from here on.
            _ => windows::forget(),
        }
    }
    slow("a report of the front", began, &[named, recorded]);
    if let Some(back) = back {
        ask(back);
        back::see_it_back(back, front);
    }
}

/// This app is about to be started, or to open a file, behind the others. If it comes forward by that, the front goes
/// back. One that isn't running has no number yet, so it is known by its name.
pub(crate) fn opening(key: &str, run: u64, ticket: Ticket) {
    called::before();
    let now = clock::now();
    if run > 0 {
        record().get_or_insert_default().behind(run, ticket, now + STARTS);
    } else {
        lock(&OPENING).asked(key, ticket, now);
        called::look_on(|| lock(&OPENING).any(clock::now()));
    }
}

/// macOS didn't start it.
pub(crate) fn not_opened(ticket: Ticket) {
    lock(&OPENING).over(ticket);
}

/// Something is about to be done to this app from behind, which can make it come forward.
pub(crate) fn behind(run: u64, ticket: Ticket) {
    // It can't come forward while it is there, and the time it has the front for is short.
    if now().app != Some(run) {
        called::before();
    }
    record().get_or_insert_default().behind(run, ticket, clock::now() + SETTLES);
}

/// macOS says that this app has ended. macOS 15 says just before that the login window is in front, and puts no other app
/// there; macOS 26 puts the one from before there (`docs/mac.md`). So if the front was only lent to this one, the person's
/// app is asked for.
fn gone(pid: i32) {
    if let Ok(run) = u64::try_from(pid) {
        let at = clock::now();
        let had = lock(&LAST.0).is_some_and(|(app, lost)| app == run && at.since(lost) < SETTLES);
        let (back, front) = {
            let mut record = record();
            let record = record.get_or_insert_default();
            let was = record.front();
            record.ended(run, at);
            let nobody = record.front().app.is_none() && (had || was.app == Some(run));
            (record.front().theirs.filter(|_| nobody), record.front())
        };
        CAME.notify_all();
        if let Some(back) = back {
            back::after_its_end(run, back, front);
        }
    }
    ears::quit(pid);
}

/// Looks at what macOS has now. Only on the main thread.
fn look() {
    note(NSWorkspace::sharedWorkspace().frontmostApplication().as_deref());
}

/// The same from any thread. The main one is waited for only for a moment: elsewhere macOS can give an old answer, and it
/// would be written down as what is so now. If it doesn't come in time, it isn't known, and nothing is written down. Says whether it is known.
fn look_from_anywhere() -> bool {
    if MainThreadMarker::new().is_some() {
        look();
        return true;
    }
    let (tell, told) = mpsc::channel();
    let ask = RcBlock::new(move || {
        look();
        let _ = tell.send(());
    });
    // SAFETY: the block holds nothing but the sending end of a channel, which may go to another thread.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&ask) };
    let known = told.recv_timeout(quirks::WHO_IS_IN_FRONT).is_ok();
    if !known {
        clock::trace("the front: the main thread is busy, so who has it isn't known");
    }
    known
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
            if let Some(key) = app.bundleIdentifier() {
                let lived =
                    app.launchDate().map(|at| Duration::from_secs_f64((-at.timeIntervalSinceNow()).max(0.0)));
                lock(&OPENING).ended(&key.to_string(), lived.unwrap_or_default(), clock::now());
            }
            gone(app.processIdentifier());
        }
    });
    hear(launched, move |n| {
        let app = n.userInfo().and_then(|u| u.objectForKey(key));
        let app = app.and_then(|a| a.downcast::<NSRunningApplication>().ok());
        if let Some(key) = app.and_then(|a| a.bundleIdentifier()) {
            lock(&OPENING).up(&key.to_string(), clock::now());
        }
        // Someone may be waiting for an app to be there.
        ears::ring();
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
    if quirks::locked() {
        return Some("the screen is locked, and nothing can come forward");
    }
    match *lock(&ASKING) {
        // It isn't locked, so the app in front has ended and no other came.
        Some("com.apple.loginwindow") | None => {}
        Some(_) => return Some(ASKS),
    }
    let typed = El::typed_into(until).and_then(NSRunningApplication::runningApplicationWithProcessIdentifier);
    let asks = typed?.bundleIdentifier().is_some_and(|key| key.to_string() == ASKS_UNSEEN);
    asks.then_some(ASKS)
}

/// Whether AppKit still has this app. One that quits is gone from there while its process may still be busy with that, and
/// who comes in front then comes because it ended. The other way round, one that was killed was still there 25 ms after its
/// process had gone, and Finder came meanwhile (macOS 26, run 52215233225). So both have to say so.
fn has_app(pid: i32) -> bool {
    apps::started(pid).is_some()
        && NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
            .is_some_and(|a| !a.isTerminated())
}

/// Has macOS put all windows of the app in front on top, in the order they have, and leave the keys where they are.
pub(crate) fn raise_all(pid: i32) {
    if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
        app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows);
    }
}

/// The app that was asked for last, until it comes, and when that was.
static EXPECTED: Mutex<Option<(u64, Moment)>> = Mutex::new(None);

/// Asks macOS, and not the app, to bring it forward. The answer says nothing; the report does.
fn ask(run: u64) {
    let from = clock::now();
    *lock(&EXPECTED) = Some((run, from));
    let locked = clock::now().since(from);
    let app = i32::try_from(run).ok().and_then(NSRunningApplication::runningApplicationWithProcessIdentifier);
    let found = clock::now().since(from);
    if let Some(app) = app {
        app.activateWithOptions(NSApplicationActivationOptions::empty());
    }
    slow("asking for the front", from, &[locked, found]);
}

/// Where the time went, if it was more than a few ms. For the trial only.
fn slow(what: &str, from: Moment, steps: &[Duration]) {
    let all = clock::now().since(from);
    if all > Duration::from_millis(15) {
        clock::trace(&format!("SLOW {what}: {all:.1?}, by steps {steps:.1?}"));
    }
}

/// What has to be known before this app comes forward. If it isn't lent the front then, [`windows::forget`].
pub fn prepare(run: u64) {
    if let Ok(pid) = i32::try_from(run) {
        windows::remember(pid);
    }
    called::before();
}

/// Lends an app the front by this permit, after [`prepare`], and says whether it was seen to have it in time. Either way
/// [`give_back`] sets things right.
pub fn lend(run: u64, ticket: Ticket, until: Moment) -> bool {
    LENT.fetch_add(1, SeqCst);
    ASKED.store(false, SeqCst);
    record().get_or_insert_default().borrowing(run, ticket);
    ask(run);
    let mut record = record();
    while record.get_or_insert_default().front().app != Some(run) {
        let left = clock::left(until);
        if left.is_zero() {
            drop(record);
            // It may still come, much later. By then the person may have put their windows in another order.
            windows::forget();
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
        look_from_anywhere();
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
