//! Telling the page's own word for what lies at a place from Chrome's guess.
//!
//! Chrome passes each question on to the page and answers at once: with what the page last said, whatever place that was for, if it
//! reaches to this one, and else with a guess from where things stand, which knows nothing of what lies over what
//! (`CachingAsyncHitTest` in Chromium). The guess stands for as long as the page is busy. So Chrome is also asked beside the control,
//! until it names something around it at the control's middle: only the page can have said that. The control named after that is the
//! page's word too, unless an answer about another place came in between. So as many such turns are asked for as answers can still come.

use engine::hands::Moment;
use objc2_core_foundation::{CGPoint, CGRect};

use crate::quirks;

/// How many turns there have to be if no earlier question is open.
const TURNS: usize = 2;
/// How many looks a place gets before the next one. A page with nothing else to do has answered by then.
const PATIENCE: usize = 3;
/// How far beside it is asked, nearer first [found within 120 for all that was tried, run 52323549949].
const BESIDE: [f64; 5] = [4.0, 14.0, 40.0, 120.0, 300.0];
/// Below, right, left and above it, and two of its corners.
const SIDES: usize = 6;

/// What Chrome names in the middle of a control.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Named {
    /// It, or something in it.
    Control,
    /// Something that it is in.
    Around,
    /// Anything else. That lies over it.
    Other,
}

/// What was seen so far at the middle of one control.
#[derive(Debug)]
pub(super) struct Looks {
    at: CGPoint,
    last: Named,
    turns: usize,
    /// How many questions about other places may still be answered, and how many of them are from before.
    open: usize,
    before: usize,
    /// Which place beside it is asked, whether that one has helped, and for how many looks it was given time.
    place: usize,
    helped: bool,
    waited: usize,
    /// How many were asked of that place.
    asked: usize,
    /// Whether the page has answered anything: a guess stays as it is.
    heard: bool,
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
    /// `open` is how many questions from before may still be answered.
    pub(super) fn new(open: usize) -> Looks {
        Looks {
            at: CGPoint::ZERO,
            last: Named::Control,
            turns: 0,
            open,
            before: open,
            place: 0,
            helped: false,
            waited: 0,
            asked: 0,
            heard: false,
        }
    }

    /// Chrome named this in the middle of where the control stands.
    pub(super) fn sees(&mut self, stands: CGRect, named: Named) -> Next {
        let at = middle(stands);
        if at != self.at {
            // It has moved, and what was asked is about another place.
            *self = Looks {
                at,
                last: named,
                heard: self.heard,
                before: self.before,
                ..Looks::new(self.open + self.asked)
            };
        }
        let last = std::mem::replace(&mut self.last, named);
        self.heard |= named == Named::Around || named != last;
        match named {
            Named::Other => self.turns = 0,
            Named::Around => self.helped = true,
            Named::Control if last == Named::Around => {
                self.turns += 1;
                if self.turns >= self.open + TURNS {
                    return Next::Sure;
                }
                return self.ask(stands);
            }
            Named::Control if self.asked == 0 => return self.ask(stands),
            Named::Control if !self.helped => {
                self.waited += 1;
                if self.waited == PATIENCE && self.place + 1 < BESIDE.len() * SIDES {
                    (self.open, self.asked, self.place) = (self.open + self.asked, 0, self.place + 1);
                    return self.ask(stands);
                }
            }
            Named::Control => {}
        }
        Next::Again
    }

    fn ask(&mut self, stands: CGRect) -> Next {
        (self.asked, self.waited) = (self.asked + 1, 0);
        Next::Beside(beside(stands, self.place))
    }

    /// Whether something else lies there, as far as is known.
    pub(super) fn covered(&self) -> bool {
        self.last == Named::Other
    }
}

/// When an app was asked something by looks that ended without being sure. Its answers can still come.
#[derive(Default)]
pub(crate) struct Open(Vec<Moment>);

impl Open {
    /// How many there still are.
    pub(super) fn count(&mut self, now: Moment) -> usize {
        self.0.retain(|at| now.since(*at) < quirks::STAYS_OPEN);
        self.0.len()
    }

    /// Adds those of a look that ended like this. As long as a page is silent it still holds all of them.
    pub(super) fn after(&mut self, looks: &Looks, now: Moment) {
        if !looks.heard {
            self.0.fill(now);
        }
        // Those beside it, and all of the middle, which say the same.
        self.0.extend(std::iter::repeat_n(now, looks.open + looks.asked + 1 - looks.before));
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
