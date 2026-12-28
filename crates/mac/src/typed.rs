//! Whether a key of the person's may have gone to an app while that had their keyboard by our doing. Only when a key was pressed is
//! ever known here, never which. The time that macOS gives for it is when it took the key in, which is when it goes to one app or
//! another. A key that was held back before that comes that much later, for everyone (macOS 26, run 52217048063).

use std::sync::Mutex;

use engine::hands::{Event, Moment, What};
use engine::record::{Front, Who};

use crate::{called, clock, ears, lock, quirks, touch};

/// A time in which an app has the person's keyboard.
struct Holds {
    pid: i32,
    /// By a list of its own that is open, or else by being in front.
    list: bool,
    from: Moment,
    to: Option<Moment>,
    /// How many keys they had pressed when this was last looked at.
    had: u32,
}

/// Those that go on, or were over only just now.
static HOLDS: Mutex<Vec<Holds>> = Mutex::new(Vec::new());
/// When a key came that may have gone to this app, until somebody takes it. It outlives what is known of the app, which can have
/// ended by that very key.
static WENT: Mutex<Vec<(i32, Moment)>> = Mutex::new(Vec::new());

/// The app has it since then. From now on it is looked at again and again, and nobody waits for that.
fn begins(all: &mut Vec<Holds>, pid: i32, list: bool, from: Moment) {
    let already = touch::last_key() >= from;
    all.push(Holds { pid, list, from, to: None, had: touch::keys().wrapping_sub(already.into()) });
    if all.len() == 1 {
        std::thread::spawn(|| {
            while look() {
                ears::next(clock::now() + quirks::WINDOW_SERVER);
            }
        });
    }
}

/// Its list came up, after this moment at the earliest.
pub(crate) fn list_opened(pid: i32, after: Moment) {
    begins(&mut lock(&HOLDS), pid, true, after);
}

pub(crate) fn list_closed(pid: i32) {
    over(&mut lock(&HOLDS), |h| h.list && h.pid == pid);
}

fn over(all: &mut [Holds], which: impl Fn(&Holds) -> bool) {
    let now = clock::now();
    all.iter_mut().filter(|h| h.to.is_none() && which(h)).for_each(|h| h.to = Some(now));
}

/// An app came forward, asked for at `asked` if it was. Until the person's app is back, or this one is theirs, it has their keys.
pub(crate) fn by_front(front: Front, asked: Moment) {
    let Some(pid) = front.app.and_then(|run| i32::try_from(run).ok()) else { return };
    let mut all = lock(&HOLDS);
    if front.app == front.theirs {
        // In an app that is theirs now their keys are where they belong.
        all.retain(|h| h.list || h.pid != pid || h.to.is_some());
        over(&mut all, |h| !h.list);
    } else if matches!(front.by, Who::Us(_)) && !all.iter().any(|h| !h.list && h.to.is_none()) {
        begins(&mut all, pid, false, asked);
        // Where a click goes from here on. Not here: the main thread mustn't be slow.
        std::thread::spawn(called::before);
    }
}

/// Since when an app has the front that isn't theirs.
pub(crate) fn lent_since() -> Option<Moment> {
    lock(&HOLDS).iter().find(|h| !h.list && h.to.is_none()).map(|h| h.from)
}

/// Notes the keys that came since the last look. Says whether there is anything left to look at.
fn look() -> bool {
    let mut all = lock(&HOLDS);
    let (keys, last, now) = (touch::keys(), touch::last_key(), clock::now());
    let before = all.len();
    all.retain_mut(|h| {
        let new = keys.wrapping_sub(std::mem::replace(&mut h.had, keys));
        let went = went(h.from, h.to.unwrap_or(now), new, last);
        lock(&WENT).extend(went.map(|at| (h.pid, at)));
        went.is_none() && h.to.is_none_or(|to| now.since(to) < quirks::KEY_COUNTS)
    });
    let (fewer, any) = (all.len() < before, !all.is_empty());
    drop(all);
    if fewer {
        ears::ring();
    }
    any
}

/// What there is to tell of this app, as of now.
pub(crate) fn take(pid: i32) -> Vec<Event> {
    look();
    let went = lock(&WENT).extract_if(.., |(of, _)| *of == pid).collect::<Vec<_>>();
    went.into_iter().map(|(_, at)| Event { at, what: What::KeyWent }).collect()
}

/// When a key came between these two, if `new` were counted since the last look and the last of all came at `last`. Of several only
/// that one's time is known, so an earlier one may have come then.
fn went(from: Moment, to: Moment, new: u32, last: Moment) -> Option<Moment> {
    let within = (from..=to).contains(&last);
    match new {
        0 => None,
        1 if !within => None,
        _ => Some(if within { last } else { from }),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_key_goes_by_its_own_time() {
        let at = |ms| Moment(Duration::from_millis(ms));
        let went = |new, last| went(at(100), at(200), new, at(last));
        assert_eq!([went(0, 150), went(1, 150)], [None, Some(at(150))]);
        // Counted late, though it came before or after.
        assert_eq!([went(1, 99), went(1, 201)], [None; 2]);
        // Two at once, of which the second was after it.
        assert_eq!(went(2, 300), Some(at(100)));
    }
}
