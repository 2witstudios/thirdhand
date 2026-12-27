//! The app in front: a record that macOS keeps up to date, never a question to an app. And the front, lent
//! to an app for a moment and given back. Why it is done this way is in `docs/mac.md`.

use std::ptr::NonNull;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use block2::RcBlock;
use hands::Moment;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplicationActivationOptions, NSRunningApplication, NSWorkspace,
    NSWorkspaceActiveSpaceDidChangeNotification, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidWakeNotification,
};
use objc2_foundation::{NSDefaultRunLoopMode, NSNotification, NSNotificationName, NSPort, NSRunLoop};

use crate::clock;

/// A process, by its number.
type Pid = i32;

/// How long giving the front back may take. It took 3 to 5 ms, 21 at the most.
const BACK: Duration = Duration::from_millis(250);

static RECORD: Mutex<Record> = Mutex::new(Record { front: None, lent: None });
/// Rings whenever macOS says something about the front.
static CAME: Condvar = Condvar::new();

/// Who is in front, and to whom we lent it.
#[derive(Debug, Default)]
struct Record {
    front: Option<Pid>,
    lent: Option<Lent>,
}

/// The front, while an app has it from us.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Lent {
    to: Pid,
    theirs: Pid,
    /// Whether it has come forward.
    came: bool,
}

impl Record {
    /// macOS says that this app is in front now.
    fn came(&mut self, pid: Option<Pid>) {
        self.front = pid;
        match &mut self.lent {
            Some(lent) if pid == Some(lent.to) => lent.came = true,
            // It had come forward and another has the front now: someone chose that one, so nothing is owed.
            Some(lent) if lent.came => self.lent = None,
            _ => {}
        }
    }

    /// Notes that this app is to have the front. False if it has it already.
    fn lend(&mut self, to: Pid) -> bool {
        if self.front == Some(to) {
            return false;
        }
        // Whoever had it before the first of two loans gets it back.
        let theirs = self.lent.map(|l| l.theirs).or(self.front);
        self.lent = theirs.filter(|t| *t != to).map(|theirs| Lent { to, theirs, came: false });
        true
    }

    /// The app that gets the front back, if it is owed to one. An app that was asked for and hasn't come
    /// may still be on its way, so then too the other one is asked for again: macOS does what it was asked
    /// last.
    fn owed(&mut self) -> Option<Pid> {
        let lent = self.lent.take()?;
        let nobody_else = self.front.is_none_or(|f| f == lent.to || f == lent.theirs);
        nobody_else.then_some(lent.theirs)
    }
}

fn record() -> MutexGuard<'static, Record> {
    RECORD.lock().unwrap_or_else(PoisonError::into_inner)
}

fn note(app: Option<&NSRunningApplication>) {
    // An app that has just ended has no number any more.
    let pid = app.map(NSRunningApplication::processIdentifier).filter(|p| *p > 0);
    record().came(pid);
    CAME.notify_all();
}

/// Looks at what macOS has, in case something was missed.
fn check() {
    note(NSWorkspace::sharedWorkspace().frontmostApplication().as_deref());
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
pub fn watch(_main: MainThreadMarker) {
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
    hear(woke, |_| check());
    hear(space, |_| check());
    // Last, so that no change falls between looking and listening.
    check();
}

/// Has the main thread hear what macOS says, for as long as the process lives. Nothing slow may run there:
/// the record is as late as the main thread is busy.
pub fn turn(_main: MainThreadMarker) -> ! {
    let turns = NSRunLoop::mainRunLoop();
    // A loop with nothing to listen to returns at once, and this would spin.
    // SAFETY: this is the main thread, whose loop it is, and the name is one that Foundation defines.
    unsafe { turns.addPort_forMode(&NSPort::port(), NSDefaultRunLoopMode) };
    loop {
        turns.run();
    }
}

/// The app in front. It isn't always the one that gets the keys: a panel like Spotlight's has those without
/// coming forward.
pub fn now() -> Option<Pid> {
    record().front
}

fn running(pid: Pid) -> Option<Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
}

/// Asks macOS for this app and waits for the record to show it. The answer to the asking says nothing.
fn bring(pid: Pid, until: Moment) -> bool {
    let Some(app) = running(pid) else { return false };
    app.activateWithOptions(NSApplicationActivationOptions::empty());
    let mut record = record();
    while record.front != Some(pid) {
        let left = clock::left(until);
        if left.is_zero() {
            return false;
        }
        record = CAME.wait_timeout(record, left).unwrap_or_else(PoisonError::into_inner).0;
    }
    true
}

/// Lends an app the front, and says whether it has it. Either way [`give_back`] sets things right.
pub fn lend(pid: Pid, until: Moment) -> bool {
    let asks = record().lend(pid);
    !asks || bring(pid, until)
}

/// Gives the front back to the app that had it, unless the person has chosen another since.
pub fn give_back() {
    let owed = record().owed();
    if let Some(theirs) = owed {
        bring(theirs, clock::now() + BACK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEIRS: Pid = 1;
    const FORM: Pid = 2;
    const OTHER: Pid = 3;

    fn lent() -> Record {
        let mut r = Record::default();
        r.came(Some(THEIRS));
        assert!(r.lend(FORM));
        r
    }

    #[test]
    fn it_goes_back_to_whoever_had_it() {
        let mut r = lent();
        r.came(Some(FORM));
        assert_eq!(r.owed(), Some(THEIRS));
        assert_eq!(r.owed(), None, "only once");
    }

    #[test]
    fn what_the_person_chose_since_stays() {
        let mut r = lent();
        r.came(Some(FORM));
        r.came(Some(OTHER));
        assert_eq!(r.owed(), None);

        let mut r = lent();
        r.came(Some(FORM));
        r.came(Some(OTHER));
        r.came(Some(FORM));
        assert_eq!(r.owed(), None, "they went back to the form themselves");

        let mut r = lent();
        r.came(Some(OTHER));
        assert_eq!(r.owed(), None, "before the form came");
    }

    #[test]
    fn one_that_never_came_is_called_off() {
        assert_eq!(lent().owed(), Some(THEIRS));
    }

    #[test]
    fn one_already_in_front_owes_nothing() {
        let mut r = Record::default();
        r.came(Some(FORM));
        assert!(!r.lend(FORM));
        assert_eq!(r.owed(), None);
    }

    #[test]
    fn two_loans_go_back_to_the_first() {
        let mut r = lent();
        r.came(Some(FORM));
        assert!(r.lend(OTHER));
        r.came(Some(OTHER));
        assert_eq!(r.owed(), Some(THEIRS));
    }
}
