//! The app the front is lent to. The person may have had it in front already, and then nothing shows it but this.

use std::sync::Mutex;

use crate::{desk, ears, lock};

/// The app, and since when.
static TO: Mutex<Option<(u32, u64)>> = Mutex::new(None);

pub(crate) fn to(pid: u32) {
    *lock(&TO) = Some((pid, ears::tick()));
}

pub(crate) fn over() {
    *lock(&TO) = None;
}

/// Since when it is lent to this app, if it is.
pub(crate) fn since(pid: u32) -> Option<u64> {
    lock(&TO).filter(|to| to.0 == pid).map(|to| to.1)
}

/// The control that had the keyboard focus before it was taken off, and its app.
static HAD: Mutex<Option<(u32, isize)>> = Mutex::new(None);

/// Takes the focus off what has it in the app the front was just lent to.
pub(crate) fn quiet(pid: u32, top: isize) {
    if let Some(had) = desk::focus_of(top) {
        *lock(&HAD) = Some((pid, had));
        desk::focus_off(had);
    }
}

pub(crate) fn had(pid: u32) -> Option<isize> {
    lock(&HAD).filter(|h| h.0 == pid).map(|h| h.1)
}

/// Gives the focus back to what had it.
pub(crate) fn wake() {
    let had = lock(&HAD).take();
    if let Some((_, had)) = had {
        let _ = desk::focus_on(had);
    }
}

pub(crate) fn app() -> Option<u32> {
    lock(&HAD).map(|h| h.0)
}
