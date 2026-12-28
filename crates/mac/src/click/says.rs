//! Telling the page's own word for what lies at a place from the browser's guess.
//!
//! Chrome and its relatives pass each question on to the page and answer at once: with what the page last said, if that thing reaches to
//! this place, and else with a guess from where things stand, which knows nothing of what lies over what (`CachingAsyncHitTest` in
//! Chromium). The guess stands for as long as the page is busy, and names a covered control. So the browser is also asked for a place
//! beside the control, where something lies that the control is in. Once it names that thing in the middle of the control, the page has
//! answered: the guess goes as deep as it can, so where the control stands it never stops at something around it. What it names after that is
//! the page's word as well, since the page answers in the order it was asked, and it was asked for the middle last.

use std::time::Duration;

use objc2_core_foundation::{CGPoint, CGRect};

use crate::quirks;

/// How far beside it is asked, nearer first [found within 120 for all that was tried, run 52323549949].
const BESIDE: [f64; 5] = [4.0, 14.0, 40.0, 120.0, 300.0];
/// Below, right, left and above it, and two of its corners.
const SIDES: usize = 6;
const PLACES: usize = BESIDE.len() * SIDES;

/// What the browser names at a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Named {
    /// The control, or something in it.
    Control,
    /// Something that it is in.
    Around,
    /// Anything else. In the middle of the control that lies over it.
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Unsure {
    Covered,
    /// The page hasn't said in time that the control lies there. If something without a name lies over it, that is all it ever says.
    Silent,
}

pub(super) trait Page {
    /// Where the control stands.
    fn stands(&mut self) -> Option<CGRect>;
    /// Asks what lies at this place. The page hears of it too.
    fn names(&mut self, at: CGPoint) -> Named;
    /// Waits, and says whether any time is left.
    fn wait(&mut self, long: Duration) -> bool;
}

/// The middle of the control, once the page itself says that it lies there, and which place beside it was asked for that. One that is known
/// already is the only one asked. Otherwise they are tried, and then the one that was found is asked once more by itself: answers about the others
/// can be late.
pub(super) fn says(page: &mut impl Page, known: Option<usize>) -> Result<(CGPoint, usize), Unsure> {
    let found = turn(page, known)?;
    if known == Some(found.1) { Ok(found) } else { turn(page, Some(found.1)) }
}

fn turn(page: &mut impl Page, known: Option<usize>) -> Result<(CGPoint, usize), Unsure> {
    let (mut place, mut stood, mut around, mut wait) = (known.unwrap_or(0), None, false, quirks::ANSWERS);
    loop {
        let stands = page.stands();
        if stands != stood {
            (stood, around) = (stands, false);
        }
        let last = stands.map_or(Named::Other, |r| page.names(middle(r)));
        let long = match (last, stands) {
            (Named::Control, Some(r)) if around => return Ok((middle(r), place)),
            (Named::Control, Some(r)) => {
                // Not heard, or both answers came between two looks. So it isn't looked at again before the page has had longer.
                let from = if known.is_some() || wait == quirks::ANSWERS { place } else { place + 1 };
                let tried =
                    (from..from + PLACES).map(|k| k % PLACES).take(if known.is_some() { 1 } else { PLACES });
                let good = tried.into_iter().find(|k| page.names(beside(r, *k)) == Named::Around);
                place = good.unwrap_or(place);
                wait *= 2;
                wait / 2
            }
            (Named::Around, _) => {
                around = true;
                quirks::ANSWERS / 2
            }
            _ => {
                around = false;
                quirks::LOOKS_THERE
            }
        };
        if !page.wait(long) {
            return Err(if last == Named::Other { Unsure::Covered } else { Unsure::Silent });
        }
    }
}

pub(super) fn middle(stands: CGRect) -> CGPoint {
    let (at, size) = (stands.origin, stands.size);
    CGPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

pub(super) fn beside(stands: CGRect, place: usize) -> CGPoint {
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
#[path = "../../tests/unit/says.rs"]
mod tests;
