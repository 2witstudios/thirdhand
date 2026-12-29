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

/// The same, and scrolled or swiped nothing: two fingers go Back in a browser, and to macOS that is scrolling. The other two are its numbers
/// for gestures, which three fingers make; whether it counts those isn't known.
pub(crate) fn unmoved() -> Duration {
    since_any(&[CGEventType::ScrollWheel, CGEventType(29), CGEventType(31)]).min(idle())
}

/// Where the pointer was when it was last looked at, and since when it is known to be there.
static POINTER: Mutex<Option<(CGPoint, Moment)>> = Mutex::new(None);

/// Where the pointer is.
pub(crate) fn pointer() -> CGPoint {
    CGEvent::location(CGEvent::new(None).as_deref())
}

/// The last click that was seen, and where the pointer was then.
static CLICK: Mutex<Option<(Moment, CGPoint)>> = Mutex::new(None);

/// Where they clicked last, as far as it was seen: where the pointer was when somebody asked first after that click. As long as an app has
/// the front from us that is asked every few milliseconds, so a hand that goes on at once doesn't change it.
pub(crate) fn clicked_at() -> CGPoint {
    let at = Moment(clock::now().0.saturating_sub(since_click()));
    seen_click(&mut lock(&CLICK), at, pointer)
}

fn seen_click(last: &mut Option<(Moment, CGPoint)>, at: Moment, is: impl Fn() -> CGPoint) -> CGPoint {
    /// By so much macOS's answers for one click differ at most [guess]. No hand clicks twice in that time.
    const SAME: Duration = Duration::from_millis(5);
    match *last {
        Some((was, place)) if at.since(was).max(was.since(at)) <= SAME => place,
        _ => last.insert((at, is())).1,
    }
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
#[path = "../tests/unit/touch.rs"]
mod tests;
