//! Looks who is in front, for as long as an app's coming forward counts as our doing. Windows doesn't report
//! every change: an app whose window was the active one in its own view already, as after a click of ours, comes
//! unreported. What a look finds is noted where a report is, so there is one record.

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;

use crate::{clock, front, lock, quirks};

static UNTIL: Mutex<Option<Moment>> = Mutex::new(None);

/// Looks from now on for this long, or longer if that was wanted before.
pub(crate) fn out(long: Duration) {
    let end = clock::now() + long;
    let before = {
        let mut until = lock(&UNTIL);
        let longer = until.map_or(end, |u| u.max(end));
        until.replace(longer)
    };
    if before.is_none() {
        drop(std::thread::spawn(looks));
    }
}

fn looks() {
    let mut seen = None;
    loop {
        std::thread::park_timeout(quirks::UNANNOUNCED);
        let mut until = lock(&UNTIL);
        if until.is_none_or(|end| end <= clock::now()) {
            *until = None;
            return;
        }
        drop(until);
        // Seen twice, as the click that brought an app may reach us just after the app is there.
        let now = front::unnoted();
        if now.is_some() && now == seen {
            front::afresh();
        }
        seen = now;
    }
}
