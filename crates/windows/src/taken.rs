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

    /// Whether somebody is sending, so that a release may still be on its way.
    pub(crate) fn sending(&self) -> bool {
        self.sending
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
mod tests {
    use super::What::{Down, Up, Wheel};
    use super::*;

    /// All that is sent until nothing waits any more, but for the presses numbered here.
    fn sent(taken: &mut Taken<u32>, but: &[u32]) -> Vec<(What, u32)> {
        let mut all = Vec::new();
        loop {
            let next = taken.next();
            if next.is_empty() {
                return all;
            }
            all.extend(taken.only(next, |n| !but.contains(n)));
        }
    }

    #[test]
    fn what_cannot_stray_passes() {
        let mut t = Taken::new();
        for what in [Down(1), Up(1), Wheel] {
            assert_eq!(t.hear(what, 0, false), Heard::Passes);
        }
        assert_eq!(t.hear(Wheel, 0, true), Heard::Passes, "the wheel alone chooses nothing");
        assert!(!t.busy());
    }

    #[test]
    fn all_that_comes_meanwhile_waits_in_its_order() {
        let mut t = Taken::new();
        assert_eq!(t.hear(Down(1), 1, true), Heard::First);
        let rest = [(Up(1), 2), (Down(2), 3), (Wheel, 4), (Up(2), 5)];
        for (what, n) in rest {
            assert_eq!(t.hear(what, n, false), Heard::Taken);
        }
        let all = [(Down(1), 1), (Up(1), 2), (Down(2), 3), (Wheel, 4), (Up(2), 5)];
        assert_eq!(t.next(), all, "together, so that nothing comes between a press and its release");
        assert_eq!(t.hear(Down(1), 6, false), Heard::Taken, "still being sent: this would overtake them");
        assert_eq!(sent(&mut t, &[]), [(Down(1), 6)]);
        assert!(!t.busy());
    }

    #[test]
    fn a_release_after_its_press_was_sent() {
        let mut t = Taken::new();
        t.hear(Down(1), 1, true);
        assert_eq!(t.next(), [(Down(1), 1)]);
        t.hear(Up(1), 2, false);
        t.hear(Down(1), 3, false);
        assert_eq!(t.next(), [(Up(1), 2)], "by itself: the press after it may be given up");
        assert_eq!(sent(&mut t, &[]), [(Down(1), 3)]);
        // A drag: the button comes up much later.
        assert_eq!(t.hear(Up(1), 4, false), Heard::Passes);
        // Right after its press, something may have come over it once more.
        assert_eq!(t.hear(Up(1), 5, true), Heard::First);
        assert_eq!(sent(&mut t, &[]), [(Up(1), 5)]);
    }

    #[test]
    fn a_release_nobody_heard_of_is_not_awaited_for_ever() {
        let mut t = Taken::new();
        t.hear(Down(1), 1, true);
        assert_eq!(sent(&mut t, &[1]), []);
        t.forget();
        assert!(!t.busy());
        assert_eq!([t.hear(Down(1), 2, false), t.hear(Up(1), 3, false)], [Heard::Passes; 2]);
    }

    #[test]
    fn a_dropped_press_takes_its_release_along_and_no_other() {
        for late in [false, true] {
            let mut t = Taken::new();
            t.hear(Down(1), 1, true);
            if !late {
                t.hear(Down(2), 2, false);
                t.hear(Up(1), 3, false);
                t.hear(Up(2), 4, false);
                assert_eq!(sent(&mut t, &[1]), [(Down(2), 2), (Up(2), 4)]);
            } else {
                assert_eq!(sent(&mut t, &[1]), []);
                assert!(t.busy(), "its release is still to come");
                assert_eq!(t.hear(Down(2), 2, false), Heard::Passes);
                assert_eq!(t.hear(Up(1), 3, false), Heard::Taken);
            }
            assert!(!t.busy());
            assert_eq!(t.hear(Up(1), 5, false), Heard::Passes, "only once");
        }
    }
}
