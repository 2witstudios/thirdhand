//! When the person last touched each app, listened to or not. What nobody can put to an app counts for all.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE};

use crate::lock;

/// In the system's milliseconds. Without an app it can have been any.
static USED: Mutex<BTreeMap<Option<u32>, u64>> = Mutex::new(BTreeMap::new());
/// The last touch before we listened. Nobody knows in which app. Until we do, it can be any at any time.
static BEFORE: AtomicU64 = AtomicU64::new(u64::MAX);

/// Now we listen, and this was the last touch until then.
pub(crate) fn begins(last: u64) {
    BEFORE.store(last, SeqCst);
}

/// Who gets this key. One for music goes to whatever plays, also behind the app in front.
pub(crate) fn whose(key: u16, front: Option<u32>) -> Option<u32> {
    front.filter(|_| !(VK_MEDIA_NEXT_TRACK.0..=VK_MEDIA_PLAY_PAUSE.0).contains(&key))
}

/// They touched this app. While the front changes nobody has it, and a window that is gone has no app (0).
pub(crate) fn touched(app: Option<u32>, tick: u64) {
    lock(&USED).insert(app.filter(|a| *a != 0), tick);
}

/// Whether the person pressed a key or a button in this app since then.
pub(crate) fn since(pid: u32, tick: u64) -> bool {
    let used = lock(&USED);
    [Some(pid), None].iter().any(|app| used.get(app).is_some_and(|at| *at >= tick))
}

/// The same, and yes if they touched something before we listened: it can have been this app.
pub(crate) fn may_be_since(pid: u32, tick: u64) -> bool {
    since(pid, tick) || BEFORE.load(SeqCst) >= tick
}

#[cfg(test)]
#[path = "../tests/unit/used.rs"]
mod tests;
