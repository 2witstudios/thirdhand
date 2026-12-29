//! Whether a key of the person's may have gone to an app while that had their keyboard by our doing. Only when a key was pressed is
//! ever known here, never which. Windows' time for it goes in steps, so near the beginning and the end it can be told though it
//! went to their own app. The other way round it never is. Test: `tests/typed.rs`.

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::{Moment, What};

use crate::{clock, ears, lock, quirks};

/// A time in which an app has the person's keyboard.
struct Holds {
    pid: u32,
    from: Moment,
    to: Option<Moment>,
    told: bool,
}

pub(crate) struct Typed {
    /// The last few, as we can hear of a key late.
    holds: Vec<Holds>,
    /// Their last key came between these two, and nobody was told of it.
    last: Option<(Moment, Moment)>,
}

static TYPED: Mutex<Typed> = Mutex::new(Typed::new());

impl Typed {
    const fn new() -> Typed {
        Typed { holds: Vec::new(), last: None }
    }

    /// An app has it since then. A key can be heard before that is.
    fn begins(&mut self, pid: u32, from: Moment) -> Option<(u32, Moment)> {
        if !self.holds.iter().any(|h| h.pid == pid && h.to.is_none()) {
            self.over(from);
            self.holds.drain(..self.holds.len().saturating_sub(7));
            self.holds.push(Holds { pid, from, to: None, told: false });
        }
        self.went()
    }

    fn over(&mut self, at: Moment) {
        self.holds.iter_mut().filter(|h| h.to.is_none()).for_each(|h| h.to = Some(at));
    }

    fn pressed(&mut self, first: Moment, last: Moment) -> Option<(u32, Moment)> {
        self.last = Some((first, last));
        self.went()
    }

    /// Whom their last key may have gone to, and when. Each time is told once.
    fn went(&mut self) -> Option<(u32, Moment)> {
        let (first, last) = self.last?;
        let within = |h: &&mut Holds| h.from <= last && h.to.is_none_or(|to| first <= to);
        let hold = self.holds.iter_mut().filter(|h| !h.told).find(within)?;
        (hold.told, self.last) = (true, None);
        Some((hold.pid, first.max(hold.from)))
    }

    /// Whether a key that isn't heard yet can still have gone to this app.
    fn open(&self, pid: u32) -> bool {
        self.holds.iter().any(|h| h.pid == pid && !h.told)
    }
}

/// `ears` is asked only once this is free again: it asks here too.
fn tell(went: impl FnOnce(&mut Typed) -> Option<(u32, Moment)>) {
    let went = went(&mut lock(&TYPED));
    if let Some((pid, at)) = went {
        ears::tell(pid, What::KeyWent, at);
    }
}

/// The app was asked to come forward then, or came by itself.
pub(crate) fn begins(pid: u32, from: Moment) {
    tell(|t| t.begins(pid, from));
}

/// What is in front now is the person's.
pub(crate) fn over() {
    lock(&TYPED).over(clock::now());
}

/// They pressed a key, about so long ago.
pub(crate) fn pressed(ago: Duration) {
    let now = clock::now();
    let back = |by: Duration| Moment(now.0.saturating_sub(by));
    tell(|t| t.pressed(back(ago + quirks::TICK), back(ago.saturating_sub(quirks::TICK))));
}

/// Whether the app may have ended by a key of theirs that isn't heard yet.
pub(crate) fn awaited(pid: u32) -> bool {
    lock(&TYPED).open(pid) && ears::unheard(ears::last_input())
}

#[cfg(test)]
#[path = "../tests/unit/typed.rs"]
mod tests;
