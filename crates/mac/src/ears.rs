//! What apps say of themselves, as it happens. macOS hands it to the main thread, which only writes it down;
//! whoever waits is woken by it and never looks again and again.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, PoisonError};

use engine::hands::{Event, Moment, What};
use objc2_application_services::{AXError, AXObserver, AXUIElement};
use objc2_core_foundation::{CFRetained, CFRunLoop, CFString, kCFRunLoopCommonModes};

use crate::ax::El;
use crate::{apps, called, clock, lock, quirks, touch};

/// Asked of the app itself, which then tells it of everything in it.
const NAMES: [&str; 26] = [
    "AXWindowCreated",
    "AXSheetCreated",
    "AXMenuOpened",
    "AXMenuClosed",
    "AXFocusedWindowChanged",
    "AXFocusedUIElementChanged",
    "AXMainWindowChanged",
    "AXDrawerCreated",
    "AXApplicationHidden",
    "AXApplicationShown",
    "AXWindowMiniaturized",
    "AXWindowDeminiaturized",
    "AXValueChanged",
    "AXTitleChanged",
    "AXCreated",
    "AXUIElementDestroyed",
    "AXSelectedChildrenChanged",
    "AXSelectedRowsChanged",
    "AXSelectedCellsChanged",
    "AXSelectedTextChanged",
    "AXRowCountChanged",
    "AXRowExpanded",
    "AXRowCollapsed",
    "AXLayoutChanged",
    "AXLoadComplete",
    "AXLiveRegionChanged",
];

/// What one app said and nobody took yet.
struct Heard {
    pid: i32,
    events: Vec<Event>,
    /// How many windows, sheets and menus it opened, ever.
    opened: usize,
}

/// What was heard of every app that is listened to.
struct Book {
    /// How often the bell rang.
    rung: usize,
    /// By a number of our own. An app that is long gone can still be named in a late call, and then it is
    /// just not here.
    apps: BTreeMap<usize, Heard>,
}

static BOOK: Mutex<Book> = Mutex::new(Book { rung: 0, apps: BTreeMap::new() });
/// Rings whenever something was written down, and when an answer has come.
static BELL: Condvar = Condvar::new();

/// Listens to one app, for as long as this lives.
pub(crate) struct Ears {
    key: usize,
    pid: i32,
    observer: Option<Observer>,
    /// How many of [`NAMES`] it was asked for so far.
    asked: usize,
}

struct Observer(CFRetained<AXObserver>);
// SAFETY: it is made and given away once, and its calls may come from any thread.
unsafe impl Send for Observer {}

unsafe extern "C-unwind" fn hear(
    _: NonNull<AXObserver>,
    _: NonNull<AXUIElement>,
    name: NonNull<CFString>,
    key: *mut c_void,
) {
    // SAFETY: macOS gives a name that lives as long as this call.
    let name = unsafe { name.as_ref() }.to_string();
    let opens = matches!(name.as_str(), "AXWindowCreated" | "AXSheetCreated" | "AXMenuOpened");
    if let Some(heard) = lock(&BOOK).apps.get_mut(&key.addr()) {
        heard.opened += usize::from(opens);
        heard.note(What::Changed);
    }
    ring();
    if opens {
        // The person may click in it. Not here: the main thread mustn't be slow.
        std::thread::spawn(called::before);
    }
}

impl Heard {
    /// Of many changes, the first and the last are enough.
    fn note(&mut self, what: What) {
        let event = Event { at: clock::now(), what };
        match &mut self.events[..] {
            [.., a, b] if a.what == what && b.what == what => *b = event,
            _ => self.events.push(event),
        }
    }
}

impl Ears {
    pub(crate) fn new(pid: i32) -> Ears {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let key = NEXT.fetch_add(1, Relaxed);
        lock(&BOOK).apps.insert(key, Heard { pid, events: Vec::new(), opened: 0 });
        Ears { key, pid, observer: None, asked: 0 }
    }

    /// Asks the app to say what happens in it, if it wasn't asked already. One that doesn't answer now is
    /// asked the next time.
    pub(crate) fn listen(&mut self, app: &El, until: Moment) {
        if self.observer.is_none() {
            self.observer = observe(self.pid);
        }
        let Some(Observer(observer)) = &self.observer else { return };
        while let Some(name) = NAMES.get(self.asked) {
            if !app.tell(observer, name, self.key, until) {
                return;
            }
            self.asked += 1;
            if self.asked == NAMES.len() {
                clock::trace("listening");
            }
        }
    }

    pub(crate) fn key(&self) -> usize {
        self.key
    }

    /// How many windows, sheets and menus were opened so far.
    pub(crate) fn opened(&self) -> usize {
        lock(&BOOK).apps.get(&self.key).map_or(0, |h| h.opened)
    }
}

impl Drop for Ears {
    fn drop(&mut self) {
        lock(&BOOK).apps.remove(&self.key);
        if let (Some(Observer(o)), Some(main)) = (&self.observer, CFRunLoop::main()) {
            // SAFETY: a source of the observer's own, and a constant.
            unsafe { main.remove_source(Some(&o.run_loop_source()), kCFRunLoopCommonModes) };
        }
    }
}

fn observe(pid: i32) -> Option<Observer> {
    let mut out = std::ptr::null_mut();
    // SAFETY: `out` is ours to write to, and what it is given belongs to us. The callback takes what this
    // kind of observer gives it.
    let observer = unsafe {
        let error = AXObserver::create(pid, Some(hear), NonNull::from(&mut out));
        NonNull::new(out).filter(|_| error == AXError::Success).map(|p| CFRetained::from_raw(p))
    }?;
    // SAFETY: as when it is taken out again.
    unsafe { CFRunLoop::main()?.add_source(Some(&observer.run_loop_source()), kCFRunLoopCommonModes) };
    Some(Observer(observer))
}

/// Wakes whoever waits, to look again.
pub(crate) fn ring() {
    lock(&BOOK).rung += 1;
    BELL.notify_all();
}

/// Tells whether a key of the person's came since there were so many of them, once macOS has counted the last one.
pub(crate) fn keys_since(pid: i32, had: u32) {
    let end = clock::now() + quirks::KEY_COUNTS;
    std::thread::spawn(move || {
        while !clock::left(end).is_zero() && touch::keys() == had {
            next(end);
        }
        if touch::keys() != had {
            clock::trace("a key of the person's may have gone to the app");
            lock(&BOOK).apps.values_mut().filter(|h| h.pid == pid).for_each(|h| h.note(What::KeyWent));
            ring();
        }
    });
}

/// An app has ended.
pub(crate) fn quit(pid: i32) {
    for heard in lock(&BOOK).apps.values_mut().filter(|h| h.pid == pid) {
        heard.note(What::Quit);
    }
    ring();
}

/// Sleeps until the bell rings, or until then.
fn sleep(from: usize, until: Moment) {
    let mut book = lock(&BOOK);
    while book.rung == from && !clock::left(until).is_zero() {
        book = BELL.wait_timeout(book, clock::left(until)).unwrap_or_else(PoisonError::into_inner).0;
    }
}

/// Waits for whatever comes next.
pub(crate) fn next(until: Moment) {
    let from = lock(&BOOK).rung;
    sleep(from, until);
}

/// Waits for this to give something, looking whenever anything was heard. It looks once even without time.
pub(crate) fn wait<T>(until: Moment, mut look: impl FnMut() -> Option<T>) -> Option<T> {
    loop {
        let from = lock(&BOOK).rung;
        let found = look();
        if found.is_some() || clock::left(until).is_zero() {
            return found;
        }
        sleep(from, until);
    }
}

/// What was heard under this number since the last call. Waits for something until then.
pub(crate) fn take(key: usize, until: Moment) -> Vec<Event> {
    let pid = lock(&BOOK).apps.get(&key).map(|h| h.pid);
    if let Some(pid) = pid.filter(|pid| !apps::runs(*pid)) {
        quit(pid);
    }
    let heard = wait(until, || {
        let events = std::mem::take(&mut lock(&BOOK).apps.get_mut(&key)?.events);
        (!events.is_empty()).then_some(events)
    });
    heard.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_wait_ends_with_the_bell_or_on_time() {
        // This process runs, though AppKit counts it among no apps. No process has the other number.
        let own = Ears::new(std::process::id().cast_signed());
        assert!(take(own.key(), clock::now()).is_empty());
        let ears = Ears::new(i32::MAX);
        let from = clock::now();
        let heard = take(ears.key(), from + Duration::from_secs(5));
        assert_eq!(heard.iter().map(|e| e.what).collect::<Vec<_>>(), [What::Quit]);
        assert!(wait(from + Duration::from_millis(30), || None::<()>).is_none());
        assert!(clock::now().since(from) >= Duration::from_millis(30));
        std::thread::scope(|s| {
            let (tell, told) = std::sync::mpsc::channel();
            s.spawn(move || {
                let _ = tell.send(7);
                ring();
            });
            assert_eq!(wait(from + Duration::from_secs(5), || told.try_recv().ok()), Some(7));
        });
        assert!(clock::now().since(from) < Duration::from_secs(4));
    }

    #[test]
    fn of_many_changes_the_first_and_the_last_are_kept() {
        let mut heard = Heard { pid: 0, events: Vec::new(), opened: 0 };
        (0..5).for_each(|_| heard.note(What::Changed));
        heard.note(What::Quit);
        assert_eq!(heard.events.len(), 3);
        assert!(heard.events[0].at < heard.events[1].at);
    }
}
