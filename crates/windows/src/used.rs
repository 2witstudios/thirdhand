//! When the person last touched each app, listened to or not. What nobody can put to an app counts for all.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE};

use crate::{claim, desk, lock};

/// In the system's milliseconds. Without an app it can have been any.
static USED: Mutex<BTreeMap<Option<u32>, u64>> = Mutex::new(BTreeMap::new());
/// The last touch before we listened. Nobody knows in which app. Until we do, it can be any at any time.
static BEFORE: AtomicU64 = AtomicU64::new(u64::MAX);

/// The same by window, for the apps whose own windows can be told apart. 0 is one that can have been for any of them.
static IN: Mutex<BTreeMap<(u32, isize), u64>> = Mutex::new(BTreeMap::new());
/// Nobody asks for what was longer ago, in the system's milliseconds.
const KEPT: u64 = 60_000;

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

/// They touched this window, or let go over it: a tab that was dragged there came with a page they had touched elsewhere.
pub(crate) fn touched_in(window: isize, tick: u64) {
    let app = desk::app_of(window);
    if app == 0 {
        return touched(None, tick);
    }
    // A list or a question can belong to one window and do something in another.
    let itself = desk::titled(window) && claim::owner(window).is_none();
    note((app, if itself { window } else { 0 }), tick);
}

fn note(place: (u32, isize), tick: u64) {
    let mut all = lock(&IN);
    all.retain(|_, at| *at + KEPT >= tick);
    all.insert(place, tick);
}

/// Whether they may have done something since then in this window of the app. Without one it is asked of the whole app.
pub(crate) fn may_be_in(pid: u32, window: Option<isize>, tick: u64) -> bool {
    let Some(window) = window else { return may_be_since(pid, tick) };
    let within = [window, 0].iter().any(|w| lock(&IN).get(&(pid, *w)).is_some_and(|at| *at >= tick));
    within || lock(&USED).get(&None).is_some_and(|at| *at >= tick) || BEFORE.load(SeqCst) >= tick
}

#[cfg(test)]
#[path = "../tests/unit/used.rs"]
mod tests;
