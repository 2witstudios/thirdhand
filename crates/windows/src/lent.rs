//! The app the front is lent to. The person may have had it in front already, and then nothing shows it but this.

use std::sync::Mutex;

use crate::{ears, lock};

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
