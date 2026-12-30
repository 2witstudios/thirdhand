//! In which windows of an app the person was last. What is known of their hands is when they last pressed a key or a button, never
//! which; and apps say when another of their windows gets the keyboard. So a key or a click counts for the window that had the keyboard
//! then, with its app in front.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;

use crate::ax::El;
use crate::{clock, front, lock, touch};

/// So long after a click the window that it was in can be told to have the keyboard [guess].
const CLICK_TOLD: Duration = Duration::from_millis(300);
/// So long after they called an app it can come forward.
const CALLED: Duration = Duration::from_secs(2);
/// So many windows are kept for each app.
const MOST: usize = 32;

/// What is known of one app that we work in.
struct Seen {
    pid: i32,
    front: bool,
    /// Which window has the keyboard while the app is in front, and since when a key or a click was meant for it.
    window: Option<El>,
    from: Moment,
    used: Vec<(El, Moment)>,
    /// When they last did something in one that isn't known.
    unknown: Option<Moment>,
    /// Since when it is listened to.
    began: Moment,
    /// The windows that got the keyboard after they did something, and when they did that: it can have been meant for these.
    /// And whether the app was in front then.
    after: Vec<(El, Moment, bool)>,
}

/// By the number that the ears have for it.
static SEEN: Mutex<BTreeMap<usize, Seen>> = Mutex::new(BTreeMap::new());

/// When they last pressed something, if that was meant for the window that has had the keyboard since `from`. A click just before
/// another window got it was in that one.
fn meant(from: Moment, now: Moment, key: Moment, click: Moment, goes: bool) -> Option<Moment> {
    let click = (!goes || now.since(click) >= CLICK_TOLD).then_some(click);
    [Some(key), click].into_iter().flatten().filter(|at| *at >= from).max()
}

/// When they last pressed a key and a button.
fn hands() -> (Moment, Moment) {
    let before = |long| Moment(clock::now().0.saturating_sub(long));
    (touch::last_key(), before(touch::since_click()))
}

impl Seen {
    fn note(&mut self, goes: bool) {
        let (key, click) = hands();
        let at = meant(self.from, clock::now(), key, click, goes).filter(|_| self.front);
        let Some(at) = at else { return };
        let Some(window) = &self.window else { return self.unknown = Some(at) };
        self.used.retain(|(w, _)| w != window);
        self.used.push((window.clone(), at));
        if self.used.len() > MOST {
            self.unknown = self.unknown.max(Some(self.used.remove(0).1));
        }
    }

    fn goes_to(&mut self, window: Option<El>) {
        if self.window == window {
            return;
        }
        self.note(true);
        let (now, click) = (clock::now(), hands().1);
        clock::trace(&format!(
            "another window has the keyboard, {:?} after their last click",
            now.since(click)
        ));
        self.from = if now.since(click) < CLICK_TOLD { click } else { now };
        if let (Some(window), Some(at)) = (&window, self.last()) {
            self.after.retain(|(w, ..)| w != window);
            self.after.push((window.clone(), at, self.front));
            let many = self.after.len().saturating_sub(MOST);
            self.after.drain(..many);
        }
        self.window = window;
    }

    /// When they last did something in any of its windows.
    fn last(&self) -> Option<Moment> {
        self.used.iter().map(|(_, at)| *at).chain(self.unknown).max()
    }
}

/// From now on this app is looked after.
pub(crate) fn watch(key: usize, pid: i32) {
    let new = Seen {
        pid,
        front: front::has(pid),
        window: None,
        from: clock::now(),
        used: Vec::new(),
        unknown: None,
        began: clock::now(),
        after: Vec::new(),
    };
    lock(&SEEN).insert(key, new);
}

pub(crate) fn forget(key: usize) {
    lock(&SEEN).remove(&key);
}

/// The app says that this window has the keyboard now.
pub(crate) fn has_keys(key: usize, window: El) {
    if let Some(seen) = lock(&SEEN).get_mut(&key) {
        seen.goes_to(Some(window));
    }
}

/// Another app is in front, which they called so long ago, unless it came because we `asked` for it.
pub(crate) fn in_front(run: Option<u64>, called: Duration, asked: bool) {
    for seen in lock(&SEEN).values_mut() {
        let front = run.is_some_and(|run| i32::try_from(run) == Ok(seen.pid));
        if seen.front && !front {
            seen.note(false);
        }
        if front && !seen.front {
            clock::trace(&format!("in front again, {called:?} after it was called, by us: {asked}"));
            seen.from = Moment(clock::now().0.saturating_sub(if called < CALLED && !asked {
                called
            } else {
                Duration::ZERO
            }));
        }
        seen.front = front;
    }
}

/// In which windows they did something, and when, and when they last did in any of this app's, if it isn't known in which. `window` has the
/// keyboard now. An app can tell late which one has it, so what they did since the last report counts for both.
pub(crate) fn uses(key: usize, window: Option<&El>) -> Vec<(Option<El>, Moment)> {
    let mut seen = lock(&SEEN);
    let Some(seen) = seen.get_mut(&key) else { return Vec::new() };
    seen.note(false);
    if let Some(window) = window.filter(|w| seen.window.as_ref() != Some(w)) {
        seen.window = Some(window.clone());
        seen.note(false);
    }
    let known = seen.used.iter().map(|(w, at)| (Some(w.clone()), *at));
    known.chain(seen.unknown.map(|at| (None, at))).collect()
}

/// Whether they can have done something in this window in this time. Nothing if the app wasn't listened to for so long.
pub(crate) fn may_have_used(key: usize, window: &El, lately: Duration) -> Option<bool> {
    let uses = uses(key, None);
    let recent = |at: Moment| clock::now().since(at) < lately;
    let seen = lock(&SEEN);
    let seen = seen.get(&key).filter(|seen| !recent(seen.began))?;
    let after = seen.after.iter().any(|(w, at, _)| w == window && recent(*at));
    Some(after || uses.iter().any(|(w, at)| recent(*at) && w.as_ref().is_none_or(|w| w == window)))
}

/// Whether this window got the keyboard after they did something in this time, with the app in front. Behind it one that we brought
/// gets it as well (run 52424634220).
pub(crate) fn may_have_brought(key: usize, window: &El, lately: Duration) -> bool {
    let recent = |at: Moment| clock::now().since(at) < lately;
    let seen = lock(&SEEN);
    seen.get(&key).is_some_and(|s| s.after.iter().any(|(w, at, front)| *front && w == window && recent(*at)))
}

#[cfg(test)]
#[path = "../tests/unit/theirs.rs"]
mod tests;
