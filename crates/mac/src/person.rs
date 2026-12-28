//! What the person can tell thirdhand at any time.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use objc2::MainThreadMarker;

use crate::apps::by_main;
use crate::hotkeys::{CONTROL, HotKey, OPTION, is_taken};

/// Control-Option-Escape.
const ESCAPE: u32 = 53;

/// Whether the stop key works.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StopKey {
    /// It does.
    Works,
    /// Another program has it for itself alone, so nothing is heard of it here. macOS doesn't tell which one.
    Taken,
    /// Not known to work: macOS won't have it, or the main thread is busy.
    Unknown,
}

/// The key, if macOS gave it.
type Kept = (Option<HotKey>, Option<Rc<dyn Fn()>>);

thread_local! {
    /// With what it does. On the main thread.
    static KEY: RefCell<Kept> = const { RefCell::new((None, None)) };
}

/// Has this called whenever the person presses Control-Option-Escape, in whatever app, for as long as the process lives. Once,
/// before [`front::turn`](crate::front::turn). It is called on the main thread, so it has to be quick.
pub fn stop_key(_: MainThreadMarker, pressed: impl Fn() + 'static) {
    KEY.set((None, Some(Rc::new(pressed))));
    take();
}

/// Whether the stop key works now. Another program can take it at any time, and macOS says nothing. It only tells who asks
/// without having the key, so that is let go and taken again: a press in between is lost. That is 0.15 ms, and 3.3 ms at
/// most in 1,200 (run 52201898043). So never ask while an agent is at work.
pub fn stop_key_now() -> StopKey {
    // If the main thread comes to it only once nobody waits any more, an agent may be at work by then.
    let waits = Arc::new(());
    let still = Arc::downgrade(&waits);
    let look = move || still.upgrade().map_or(StopKey::Unknown, |_| take());
    by_main(look).unwrap_or(StopKey::Unknown)
}

fn take() -> StopKey {
    KEY.with_borrow_mut(|(key, does)| {
        let Some(does) = does.clone() else { return StopKey::Unknown };
        *key = None;
        let taken = is_taken(ESCAPE, CONTROL | OPTION);
        // Also if another has it: once that one has ended, it works again.
        *key = HotKey::new(ESCAPE, CONTROL | OPTION, move || does());
        match key {
            _ if taken => StopKey::Taken,
            Some(_) => StopKey::Works,
            None => StopKey::Unknown,
        }
    })
}
