//! Why a call can't go on. Looked at before its first question, while one is open, before each step and all through a wait.

use std::sync::atomic::Ordering;

use crate::engine::Engine;
use crate::guard::Ask;

/// A call that is under way.
pub(crate) struct Going<'a> {
    pub(crate) person: &'a dyn Ask,
    pub(crate) cancelled: &'a dyn Fn() -> bool,
    /// How often the person had stopped everything when it began.
    pub(crate) stops: u64,
}

impl Engine {
    /// Why nobody wants this call any more: the person stopped it, or the agent did.
    pub(crate) fn unwanted(&self, call: &Going<'_>) -> Option<&'static str> {
        if self.stopped.load(Ordering::SeqCst) {
            return Some("Stopped by the person. Don't retry until they resume.");
        }
        if self.jobs.stops() != call.stops {
            return Some(
                "Stopped by the person while this ran. They let agents go on since, but not with this.",
            );
        }
        (call.cancelled)().then_some("Cancelled.")
    }

    /// The same, or that nothing can be done on this computer now.
    pub(crate) fn halted(&self, call: &Going<'_>) -> Option<&'static str> {
        self.unwanted(call).or_else(|| self.hands.shut())
    }
}
