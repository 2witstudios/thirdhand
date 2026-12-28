//! Which windows of an app are ours to type in. The person can have others in the same app, and a key goes to whichever has the
//! cursor. Ours are those that something was used in, their sheets, and what opened during a step of ours while the person did nothing
//! there. One that turned up between two steps isn't known to be ours until something in it is used.

use std::time::Duration;

use engine::hands::Moment;
use engine::view::Control;

use super::Session;
use crate::ax::{El, Lost};
use crate::ears::Opened;
use crate::{clock, front, touch};

/// The engine goes on asking for as long as a step lasts, and an agent takes longer than this from one call to the next [guess].
const GOES_ON: Duration = Duration::from_millis(500);
/// So long after a click or a key of the person's a window can still come of it [guess].
const COMES_LATER: Duration = Duration::from_secs(1);
/// As long as the engine waits for an app that it started.
pub(crate) const STARTS: Duration = Duration::from_secs(10);
/// So many are kept.
const MOST: usize = 16;

/// A step of ours, from what was done until the engine last asked something about it.
#[derive(Clone, Copy, Debug)]
struct Step {
    from: Moment,
    to: Moment,
    /// Whether the person may have been in the app then.
    theirs: bool,
}

#[derive(Default)]
pub(crate) struct Ours {
    /// The one used last at the end.
    windows: Vec<El>,
    step: Option<Step>,
    /// This step started the app, so what it shows first is ours.
    started: bool,
}

/// Whether this app has the front, or had it so shortly ago that a window may still come of what was done there.
pub(crate) fn in_use(pid: i32) -> bool {
    let lost = || u64::try_from(pid).ok().and_then(front::lost_by);
    front::has(pid) || lost().is_some_and(|at| clock::now().since(at) < COMES_LATER)
}

/// Whether a window came of this step: it opened while that went on, and the person did nothing in the app that it can come of.
fn of_it(step: Step, at: Moment, touched: Moment, in_use: bool) -> bool {
    let theirs = (step.theirs || in_use) && step.from.since(touched) < COMES_LATER;
    (step.from..=step.to).contains(&at) && !theirs
}

impl Ours {
    /// For an app that a step of ours started then, whose windows come only now.
    pub(crate) fn started(from: Moment) -> Ours {
        Ours {
            windows: Vec::new(),
            step: Some(Step { from, to: clock::now(), theirs: false }),
            started: true,
        }
    }

    /// The engine asks something, so its step isn't over.
    pub(crate) fn goes_on(&mut self) {
        let now = clock::now();
        if let Some(step) = self.step.as_mut().filter(|s| now.since(s.to) < GOES_ON) {
            step.to = now;
        }
    }

    /// Takes in what opened by the step before this one.
    fn take(&mut self, opened: Vec<Opened>) {
        for o in opened {
            let ours = self.step.is_some_and(|step| of_it(step, o.at, o.touched, o.in_use));
            if let Some(step) = self.step {
                let (came, over) = (o.at.since(step.from), step.to.since(step.from));
                clock::trace(&format!(
                    "a window came {came:?} after a step began that took {over:?}, ours: {ours}"
                ));
            }
            if ours {
                self.add(o.window);
            }
        }
    }

    fn add(&mut self, window: El) {
        self.windows.retain(|w| *w != window);
        self.windows.push(window);
        let more = self.windows.len().saturating_sub(MOST);
        self.windows.drain(..more);
    }
}

impl Session {
    /// A step begins, after which the one before is over.
    pub(crate) fn begins(&mut self) {
        self.ours.goes_on();
        self.ours.take(self.ears.take_opened());
        let now = clock::now();
        self.ours.step = Some(Step { from: now, to: now, theirs: in_use(self.pid) });
        self.ours.started = false;
    }

    /// The window that this is in.
    pub(crate) fn window_of(&self, c: &Control, until: Moment) -> Option<El> {
        self.kept.el(c.id)?.get("AXWindow", until).ok()?.element()
    }

    /// Something in this window was used. If it isn't known which one, nor is it any more which one was used last.
    pub(crate) fn used(&mut self, window: Option<El>) {
        match window {
            Some(window) => self.ours.add(window),
            None => self.ours.windows.clear(),
        }
    }

    /// These windows were read. The first ones of an app that we started are ours.
    pub(super) fn shows(&mut self, windows: &[El]) {
        self.ours.goes_on();
        let going = self.ours.step.is_some_and(|s| clock::now().since(s.to) < GOES_ON);
        if !self.ours.started || going && windows.is_empty() {
            return;
        }
        self.ours.started = false;
        if going && !(in_use(self.pid) && touch::idle() < COMES_LATER) {
            windows.iter().cloned().for_each(|w| self.ours.add(w));
        }
    }

    /// Whether this is a window of ours: `AXFocusedWindow`, which gets the keys, or `AXMainWindow`, which a menu's command is for. While
    /// the person is in this app only the one used last is, since they can have gone on in any other. Our Tab took their cursor out of
    /// their text in another window of the same app (Chrome on macOS 15 and 26, run 52222673159).
    pub(crate) fn is_ours(&mut self, which: &'static str, until: Moment) -> bool {
        let gone = |w: &El| w.get("AXRole", until).err() == Some(Lost::Gone);
        // A dialog that has closed gives way to the window it came from.
        while self.ours.windows.pop_if(|w| gone(w)).is_some() {}
        let from = if self.has_the_person() { self.ours.windows.len().saturating_sub(1) } else { 0 };
        let ours = &self.ours.windows[from..];
        let mut window = self.app.get(which, until).ok().and_then(|w| w.element());
        // A sheet is in the window it belongs to, and can have one of its own.
        for _ in 0..4 {
            let Some(w) = window else { return false };
            if ours.contains(&w) {
                return true;
            }
            window = w.get("AXParent", until).ok().and_then(|p| p.element());
        }
        false
    }

    /// Whether the person has this app in front, and not we.
    pub(crate) fn has_the_person(&self) -> bool {
        let now = front::now();
        front::has(self.pid) && now.app == now.theirs
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ours.rs"]
mod tests;
