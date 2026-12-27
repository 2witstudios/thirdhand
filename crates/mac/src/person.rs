//! What the person can tell thirdhand at any time.

use objc2::MainThreadMarker;

use crate::hotkeys::{CONTROL, HotKey, OPTION, is_taken};

/// The stop key as the person is told it.
pub const STOP: &str = "Control-Option-Escape";
const ESCAPE: u32 = 53;

/// Whether the stop key works.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StopKey {
    /// It does.
    Works,
    /// Another program has the same keys. Mostly both hear of them, as two copies of thirdhand do. If that one took them
    /// for itself alone, only that one does, and macOS doesn't tell which it is. So the person should be told.
    Shared,
    /// macOS won't have it.
    Refused,
}

/// Has this called whenever the person presses [`STOP`], in whatever app, for as long as the process lives. Once, before
/// [`front::turn`](crate::front::turn). It is called on the main thread, so it has to be quick.
pub fn stop_key(_: MainThreadMarker, pressed: impl Fn() + 'static) -> StopKey {
    let taken = is_taken(ESCAPE, CONTROL | OPTION);
    let Some(key) = HotKey::new(ESCAPE, CONTROL | OPTION, pressed) else { return StopKey::Refused };
    std::mem::forget(key);
    if taken { StopKey::Shared } else { StopKey::Works }
}
