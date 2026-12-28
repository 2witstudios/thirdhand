//! What of the person's mouse is held back for a moment: which part waits, which passes, and what goes with
//! what. A click stays whole: nobody gets a release without its press, or a press that is never released.

use std::collections::VecDeque;

/// What the mouse did, apart from moving.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum What {
    /// A button went down. They are told apart by a number.
    Down(u32),
    /// It came up again.
    Up(u32),
    /// The wheel was turned.
    Wheel,
}

/// What becomes of something the mouse did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Heard {
    /// It goes on as it came.
    Passes,
    /// It was taken. Somebody has to begin sending what waits.
    First,
    /// It was taken. Whoever sends will come to it, or its click was dropped.
    Taken,
}

/// What waits, `T` being all there is to know about it.
pub(crate) struct Taken<T> {
    waiting: VecDeque<(What, T)>,
    /// Somebody is sending. All that comes meanwhile waits behind it.
    sending: bool,
    /// Buttons whose press was dropped and that are still down.
    dropped: Vec<u32>,
}

impl<T> Taken<T> {
    pub(crate) const fn new() -> Taken<T> {
        Taken { waiting: VecDeque::new(), sending: false, dropped: Vec::new() }
    }

    /// `strays` says whether it could land in the wrong window. The wheel begins nothing.
    /// A release does: its press may have come just before, and its window doesn't hold on to the mouse yet.
    pub(crate) fn hear(&mut self, what: What, about: T, strays: bool) -> Heard {
        if self.sending {
            self.waiting.push_back((what, about));
            return Heard::Taken;
        }
        if self.goes_with_dropped(what) {
            return Heard::Taken;
        }
        if !strays || what == What::Wheel {
            return Heard::Passes;
        }
        self.waiting.push_back((what, about));
        self.sending = true;
        Heard::First
    }

    /// What is to be sent next, together. After the last of it, what comes passes again. Releases of what was
    /// pressed before go by themselves: they can't be given up, and what a press begins can.
    pub(crate) fn next(&mut self) -> Vec<(What, T)> {
        let press = |(what, _): &(What, T)| matches!(what, What::Down(_));
        let end = match self.waiting.iter().position(press) {
            None | Some(0) => self.waiting.len(),
            Some(first) => first,
        };
        self.sending = end > 0;
        self.waiting.drain(..end).collect()
    }

    /// These without the presses that aren't `fine`, and without what goes with those.
    pub(crate) fn only(&mut self, all: Vec<(What, T)>, fine: impl Fn(&T) -> bool) -> Vec<(What, T)> {
        let mut stay = Vec::new();
        for (what, about) in all {
            match what {
                What::Down(button) if !fine(&about) => self.dropped.push(button),
                _ if self.goes_with_dropped(what) => {}
                _ => stay.push((what, about)),
            }
        }
        stay
    }

    /// Whether something still has to pass through here.
    pub(crate) fn busy(&self) -> bool {
        self.sending || !self.dropped.is_empty()
    }

    /// Nobody listens any more, so no release is awaited.
    pub(crate) fn forget(&mut self) {
        self.dropped.clear();
    }

    fn goes_with_dropped(&mut self, what: What) -> bool {
        let What::Up(button) = what else { return false };
        let before = self.dropped.len();
        self.dropped.retain(|b| *b != button);
        self.dropped.len() < before
    }
}

#[cfg(test)]
#[path = "../tests/unit/taken.rs"]
mod tests;
