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

/// A click of ours, which macOS counts as the person's whatever it was made with (270 of 270 on each of macOS 15 and 26, run
/// 52191578498). So it is known by when it was posted.
struct Ours {
    kind: CGEventType,
    from: Moment,
    to: Moment,
    /// How long since the person had done this themselves, at `from`.
    before: Duration,
}

/// The last one, by its parts.
static OURS: Mutex<Vec<Ours>> = Mutex::new(Vec::new());

/// Does something that is one movement of the pointer and one click, by macOS's count, and has it not counted as the
/// person's. If there was more than that meanwhile, theirs was among it, and it counts.
pub(crate) fn by_us(does: impl FnOnce()) {
    const PARTS: [CGEventType; 2] = [CGEventType::MouseMoved, CGEventType::LeftMouseDown];
    let count =
        || PARTS.map(|k| CGEventSource::counter_for_event_type(CGEventSourceStateID::HIDSystemState, k));
    let (before, counted, from) = (PARTS.map(since), count(), clock::now());
    // Others may ask while it is done.
    let part = |(kind, before)| Ours { kind, from, to: from + Duration::from_secs(1), before };
    *lock(&OURS) = PARTS.into_iter().zip(before).map(part).collect();
    does();
    let (to, now) = (clock::now(), count());
    let mut ours = lock(&OURS);
    ours.iter_mut().for_each(|o| o.to = to);
    let mut one = counted.into_iter().zip(now).map(|(was, is)| is.wrapping_sub(was) == 1);
    ours.retain(|_| one.next() == Some(true));
}

/// How long since the person last did this, if macOS says that it was done so long ago.
fn theirs(ours: Option<&Ours>, said: Duration, now: Moment) -> Duration {
    match ours {
        Some(o) if (now.since(o.to)..=now.since(o.from)).contains(&said) => o.before + now.since(o.from),
        _ => said,
    }
}

fn since(kind: CGEventType) -> Duration {
    let said = CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::HIDSystemState, kind);
    let said = Duration::try_from_secs_f64(said).unwrap_or(Duration::MAX);
    theirs(lock(&OURS).iter().find(|o| o.kind == kind), said, clock::now())
}

/// How long since the person last did any of these.
fn since_any(kinds: &[CGEventType]) -> Duration {
    kinds.iter().copied().map(since).min().unwrap_or(Duration::MAX)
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

/// How many keys the person has pressed since the computer started. Never which.
pub(crate) fn keys() -> u32 {
    CGEventSource::counter_for_event_type(CGEventSourceStateID::HIDSystemState, CGEventType::KeyDown)
}

/// When they pressed the last one, as macOS says.
pub(crate) fn last_key() -> Moment {
    Moment(clock::now().0.saturating_sub(since_any(&TOUCHES[..1])))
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

    #[test]
    fn a_click_of_ours_leaves_the_person_as_still_as_they_were() {
        let (ms, at) = (Duration::from_millis, |n| Moment(Duration::from_millis(n)));
        let ours = Ours { kind: CGEventType::LeftMouseDown, from: at(5000), to: at(5050), before: ms(2000) };
        let says = |said, now| theirs(Some(&ours), ms(said), at(now)).as_millis();
        // macOS means ours, right after it and later.
        assert_eq!([says(20, 5050), says(180, 5200)], [2050, 2200]);
        // They clicked after it, or before and ours never came.
        assert_eq!([says(100, 5200), says(2200, 5200)], [100, 2200]);
        assert_eq!(theirs(None, ms(180), at(5200)), ms(180));
    }
}
