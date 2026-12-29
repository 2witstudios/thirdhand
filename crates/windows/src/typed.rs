//! Whether a key of the person's may have gone to an app while that had their keyboard by our doing. Only when a key was pressed is
//! ever known here, never which. It all goes by the system's milliseconds, as a key's own time does. They go in steps of 16, so near
//! the beginning and the end a key can be told though it went to their own app. The other way round only if Windows doesn't report that
//! an app came, or reports it only before it is there, or if it was gone again before anybody looked. Test: `tests/typed.rs`.

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::{Moment, What};

use crate::{clock, ears, lock};

/// A time in which an app has the person's keyboard.
struct Holds {
    pid: u32,
    from: u64,
    to: Option<u64>,
    told: bool,
}

pub(crate) struct Typed {
    /// The last few, as we can hear of a key late.
    holds: Vec<Holds>,
    /// When their last key came, if nobody was told of it.
    last: Option<u64>,
}

static TYPED: Mutex<Typed> = Mutex::new(Typed::new());

impl Typed {
    const fn new() -> Typed {
        Typed { holds: Vec::new(), last: None }
    }

    /// An app has it since then. A key can be heard before that is.
    fn begins(&mut self, pid: u32, from: u64) -> Option<(u32, u64)> {
        if self.holds.last().is_none_or(|h| h.pid != pid || h.to.is_some()) {
            self.over(from);
            self.holds.drain(..self.holds.len().saturating_sub(7));
            self.holds.push(Holds { pid, from, to: None, told: false });
        }
        self.since(pid, from)
    }

    /// It came then. That can be known only after it was seen, and even once it is gone.
    fn since(&mut self, pid: u32, from: u64) -> Option<(u32, u64)> {
        if let Some(hold) = self.holds.iter_mut().rev().find(|h| h.pid == pid) {
            hold.from = hold.from.min(from);
        }
        self.went()
    }

    fn over(&mut self, at: u64) {
        self.holds.iter_mut().filter(|h| h.to.is_none()).for_each(|h| h.to = Some(at));
    }

    fn pressed(&mut self, at: u64) -> Option<(u32, u64)> {
        self.last = Some(at);
        self.went()
    }

    /// Whom their last key may have gone to, and when. Each time is told once.
    fn went(&mut self) -> Option<(u32, u64)> {
        let at = self.last?;
        let within = |h: &&mut Holds| h.from <= at && h.to.is_none_or(|to| at <= to);
        let hold = self.holds.iter_mut().filter(|h| !h.told).find(within)?;
        (hold.told, self.last) = (true, None);
        Some((hold.pid, at))
    }
}

/// `ears` is asked only once this is free again: it asks here too.
fn tell(went: impl FnOnce(&mut Typed) -> Option<(u32, u64)>) {
    let went = went(&mut lock(&TYPED));
    if let Some((pid, at)) = went {
        let ago = Duration::from_millis(ears::tick().saturating_sub(at));
        ears::tell(pid, What::KeyWent, Moment(clock::now().0.saturating_sub(ago)));
    }
}

/// The app was asked to come forward then, or came by itself.
pub(crate) fn begins(pid: u32, from: u64) {
    tell(|t| t.begins(pid, from));
}

/// Windows reports that it came then.
pub(crate) fn since(pid: u32, at: u64) {
    tell(|t| t.since(pid, at));
}

/// What is in front now is the person's.
pub(crate) fn over() {
    lock(&TYPED).over(ears::tick());
}

/// They pressed a key then.
pub(crate) fn pressed(at: u64) {
    tell(|t| t.pressed(at));
}

#[cfg(test)]
#[path = "../tests/unit/typed.rs"]
mod tests;
