//! What the person's hands do, by macOS's own counts: when a key or a button was last pressed and whether one is held,
//! never which key it was.

use std::sync::Mutex;
use std::time::Duration;

use engine::hands::Moment;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventType, CGMouseButton,
};

use crate::front::back::Hands;
use crate::{clock, lock, quirks};

/// What the person does at the keyboard and the mouse, the buttons last.
const TOUCHES: [CGEventType; 5] = [
    CGEventType::KeyDown,
    CGEventType::FlagsChanged,
    CGEventType::LeftMouseDown,
    CGEventType::RightMouseDown,
    CGEventType::OtherMouseDown,
];

/// How long since the person last did any of these.
fn since_any(kinds: &[CGEventType]) -> Duration {
    let since =
        |what| CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, what);
    let least = kinds.iter().copied().map(since).fold(f64::INFINITY, f64::min);
    Duration::try_from_secs_f64(least).unwrap_or(Duration::MAX)
}

/// How long since the person last touched the keyboard or pressed a mouse button.
pub(crate) fn idle() -> Duration {
    since_any(&TOUCHES)
}

/// Where the pointer was when it was last looked at, and since when it is known to be there.
static POINTER: Mutex<Option<(CGPoint, Moment)>> = Mutex::new(None);

/// Where the pointer is.
pub(crate) fn pointer() -> CGPoint {
    CGEvent::location(CGEvent::new(None).as_deref())
}

/// How long the person's hands have been still for certain, their pointer too: a hand on its way to a click would
/// land in the app that comes forward. macOS counts movement late, so where the pointer is counts as well.
///
/// Nobody who holds a mouse button or a key like Command is still: what they drag would drop into that app, and the app
/// switcher is open for as long as Command is held.
pub(crate) fn still() -> Duration {
    if holds() {
        return Duration::ZERO;
    }
    let said =
        since_any(&[CGEventType::MouseMoved, CGEventType::LeftMouseDragged, CGEventType::RightMouseDragged]);
    let scrolled = since_any(&[CGEventType::ScrollWheel]);
    let seen = seen_still(&mut lock(&POINTER), pointer(), clock::now());
    seen.max(said.saturating_sub(quirks::COUNTS_LATE)).min(scrolled).min(idle())
}

/// Whether the person holds a mouse button down, or a key that goes with others.
fn holds() -> bool {
    const HELD: CGEventFlags = CGEventFlags::MaskCommand
        .union(CGEventFlags::MaskShift)
        .union(CGEventFlags::MaskAlternate)
        .union(CGEventFlags::MaskControl);
    let state = CGEventSourceStateID::HIDSystemState;
    [CGMouseButton::Left, CGMouseButton::Right, CGMouseButton::Center]
        .into_iter()
        .any(|b| CGEventSource::button_state(state, b))
        || CGEventSource::flags_state(state).intersects(HELD)
}

/// How long the pointer was seen where it is now.
fn seen_still(was: &mut Option<(CGPoint, Moment)>, is: CGPoint, now: Moment) -> Duration {
    match was {
        Some((at, since)) if *at == is => now.since(*since),
        _ => {
            *was = Some((is, now));
            Duration::ZERO
        }
    }
}

/// Their last click and their last key.
pub(crate) fn hands() -> Hands {
    Hands { at: clock::now(), click: since_click(), key: since_any(&TOUCHES[..1]) }
}

/// How long since the person last pressed a mouse button. No key counts as their calling an app: thirdhand listens to
/// none, so it can't tell which one it was. The app switcher does, by its window ([`crate::called`]).
pub(crate) fn since_click() -> Duration {
    since_any(&TOUCHES[2..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_is_still_from_when_it_was_first_seen_there() {
        let (mut was, at) = (None, |ms| Moment(Duration::from_millis(ms)));
        let mut look = |x, ms| seen_still(&mut was, CGPoint::new(x, 0.0), at(ms)).as_millis();
        assert_eq!([look(1.0, 100), look(1.0, 400), look(2.0, 500), look(2.0, 1200)], [0, 300, 0, 700]);
    }
}
