//! Telling the page's own word for what lies at a place from Chrome's guess.
//!
//! Chrome passes the question on to the page and answers at once: with what the page last said, if the place is within that thing, and
//! else with a guess from where things stand, which knows nothing of what lies over what (`CachingAsyncHitTest` in Chromium). The guess
//! stands for as long as the page is busy. So Chrome is also asked beside the control, until it names something else at the control's
//! middle: what the page has there and what holds both. From then on it is the control only once the page has said so.

use objc2_core_foundation::{CGPoint, CGRect};

/// How often the answer has to turn to the control. Once could be an answer to an earlier question.
const TURNS: u8 = 2;
/// How far beside it is asked, nearer first [found within 120 for all that was tried, run 52323549949].
const BESIDE: [f64; 5] = [4.0, 14.0, 40.0, 120.0, 300.0];
/// Below, right, left and above it, and two of its corners.
const SIDES: usize = 6;

/// What was seen so far at the middle of one control.
pub(super) struct Looks {
    at: CGPoint,
    /// Something else was named there last.
    other: bool,
    turns: u8,
    /// Which place beside it is asked, and whether it has been.
    place: usize,
    asked: bool,
}

/// What to do after a look.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Next {
    /// The page has said that the control lies there.
    Sure,
    /// Ask there too, then look again.
    Beside(CGPoint),
    Again,
}

impl Looks {
    /// `place` is one that has helped before.
    pub(super) fn new(place: usize) -> Looks {
        Looks { at: CGPoint::ZERO, other: false, turns: 0, place, asked: false }
    }

    /// Whether Chrome named the control in the middle of where it stands.
    pub(super) fn sees(&mut self, stands: CGRect, there: bool) -> Next {
        let at = middle(stands);
        if at != self.at {
            // It has moved, and what was said is about another place.
            *self = Looks { at, ..Looks::new(self.place) };
        }
        if !there {
            self.other = true;
            return Next::Again;
        }
        if self.other {
            self.turns += 1;
            if self.turns == TURNS {
                return Next::Sure;
            }
        } else if self.asked {
            self.place = (self.place + 1) % (BESIDE.len() * SIDES);
        }
        (self.other, self.asked) = (false, true);
        Next::Beside(beside(stands, self.place))
    }

    /// Whether something else lies there, as far as is known.
    pub(super) fn covered(&self) -> bool {
        self.other
    }

    pub(super) fn place(&self) -> usize {
        self.place
    }
}

pub(super) fn middle(stands: CGRect) -> CGPoint {
    let (at, size) = (stands.origin, stands.size);
    CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn beside(stands: CGRect, place: usize) -> CGPoint {
    let (by, middle) = (BESIDE[place / SIDES], middle(stands));
    let (left, top) = (stands.origin.x - by, stands.origin.y - by);
    let (right, below) = (left + stands.size.width + 2.0 * by, top + stands.size.height + 2.0 * by);
    let (x, y) = match place % SIDES {
        0 => (middle.x, below),
        1 => (right, middle.y),
        2 => (left, middle.y),
        3 => (middle.x, top),
        4 => (right, below),
        _ => (left, top),
    };
    CGPoint::new(x, y)
}

#[cfg(test)]
#[path = "../../tests/unit/looks.rs"]
mod tests;
