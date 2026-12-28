//! A real click, for what is on a page and takes no press. Chrome says yes to a press of such a control and does nothing
//! (`docs/mac.md`). A click goes to whatever lies under it, so it needs the front, and the person's pointer for a moment.

use std::time::Duration;

use engine::hands::{Answer, Moment};
use engine::view::{Control, Role, Tick};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGError, CGEvent, CGEventField, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGGetDisplaysWithPoint, CGMouseButton, CGWarpMouseCursorPosition,
};

use crate::act::{No, perform};
use crate::ax::{El, Lost};
use crate::session::Session;
use crate::{clock, ears, front, quirks, touch, windows};

mod looks;
use looks::{Looks, Next, middle};

const COVERED: &str = "it takes only a real click, and something lies over it or it is off the screen";
const UNKNOWN: &str = "it takes only a real click, and the page hasn't said in time whether something lies over it. Try again in a moment";

/// Whether this names no press, though its kind has one.
pub(crate) fn is_needed(el: &El, c: &Control, until: Moment) -> Result<bool, No> {
    use Role::{Button, Checkbox, Link, Radio, Switch, Tab};
    if !c.place.is_page() || !matches!(c.role, Button | Checkbox | Link | Radio | Switch | Tab) {
        return Ok(false);
    }
    match el.actions(until) {
        Ok(names) => Ok(!names.iter().any(|n| n == "AXPress" || n == "AXPick")),
        Err(Lost::Nothing | Lost::Unclear) => Ok(false),
        Err(lost) => Err(lost.into()),
    }
}

/// Clicks it, once the app has been lent the front for that. Before, one that only ever goes on is pressed: some take that
/// all the same. If it isn't on after that, nothing came of it.
pub(crate) fn act(s: &mut Session, c: &Control, el: &El, until: Moment) -> Result<Answer, No> {
    let aimed = s.aimed.take().filter(|(id, at, _)| *id == c.id && clock::now().since(*at) < quirks::AIMED);
    if let Some((.., place)) = aimed.filter(|_| front::has(s.pid)) {
        return click(s, c, el, place, until);
    }
    if matches!(c.role, Role::Radio | Role::Tab) {
        match perform(s, el, &["AXPress"], until) {
            Ok(Answer::Told) => {}
            Err(No::Cannot(_)) => return ask(s, c, el, until),
            other => return other,
        }
        // What refuses can say for a moment that it is on.
        pause(quirks::TICK_LASTS, until);
        match s.same(c, until) {
            Ok(_) if is_on(s, el, until) => return Ok(Answer::Told),
            Ok(_) => {}
            // The press did something.
            Err(No::Gone | No::Changed | No::Disabled) => return Ok(Answer::Shown),
            Err(_) => return Ok(Answer::Silent),
        }
    }
    ask(s, c, el, until)
}

/// Brings it into view, and says that it needs the front. Not if a click wouldn't reach it even then.
fn ask(s: &mut Session, c: &Control, el: &El, until: Moment) -> Result<Answer, No> {
    let _ = el.perform("AXScrollToVisible", until);
    let sure = aim(s, el, 0, until.min(clock::now() + quirks::SCROLLS));
    let (_, place) = sure.map_err(|no| if no == No::Changed { No::Cannot(UNKNOWN) } else { no })?;
    s.aimed = Some((c.id, clock::now(), place));
    Err(No::Front)
}

/// Its middle, once the page itself says that this is what lies there, and the place beside it that helped to know. `Changed` if
/// the page hasn't said anything in time.
fn aim(s: &Session, el: &El, place: usize, until: Moment) -> Result<(CGPoint, usize), No> {
    let (from, mut looks) = (clock::now(), Looks::new(place));
    let took = |how| clock::trace(&format!("what lies there: {how} after {:?}", clock::now().since(from)));
    loop {
        let stands = el.stands(until).ok();
        let next = stands.map(|at| looks.sees(at, lies_at(s, el, middle(at), until)));
        match (next, stands) {
            (Some(Next::Sure), Some(at)) => {
                took("the control");
                return Ok((middle(at), looks.place()));
            }
            (Some(Next::Beside(at)), _) => drop(s.app.at(at, until)),
            _ => {}
        }
        if clock::left(until).is_zero() {
            took("not known, or something else");
            return Err(if next.is_none() || looks.covered() { No::Cannot(COVERED) } else { No::Changed });
        }
        pause(quirks::LOOKS_THERE, until);
    }
}

/// Whether this or something in it is what the app has at that place.
fn lies_at(s: &Session, el: &El, at: CGPoint, until: Moment) -> bool {
    let mut found = s.app.at(at, until).ok();
    for _ in 0..quirks::DEEP {
        let Some(on) = found else { return false };
        if on == *el {
            return true;
        }
        found = on.get("AXParent", until).ok().and_then(|up| up.element());
    }
    false
}

fn pause(long: Duration, until: Moment) {
    ears::wait(until.min(clock::now() + long), || None::<()>);
}

fn is_on(s: &mut Session, el: &El, until: Moment) -> bool {
    matches!(s.told(el, until), Ok(Some(now)) if now.tick == Some(Tick::On) || now.selected)
}

fn click(s: &mut Session, c: &Control, el: &El, place: usize, until: Moment) -> Result<Answer, No> {
    let (at, _) = aim(s, el, place, until.min(clock::now() + quirks::STILL_THERE))?;
    let mut displays = 0;
    // SAFETY: none is asked for by name, only how many there are, and the number is ours.
    let known = unsafe { CGGetDisplaysWithPoint(at, 0, std::ptr::null_mut(), &raw mut displays) };
    // A window of another app can lie over it, also with this one in front.
    if known != CGError::Success
        || displays == 0
        || windows::lying().and_then(|all| all.whose(at)) != Some(s.pid)
    {
        return Err(No::Cannot(COVERED));
    }
    // Of its own, so that what the person holds down isn't added.
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    let kinds = [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp];
    let made = kinds.map(|kind| CGEvent::new_mouse_event(source.as_deref(), kind, at, CGMouseButton::Left));
    let [Some(moved), Some(down), Some(up)] = made else { return Err(No::Cannot("macOS made no click")) };
    for event in [&down, &up] {
        CGEvent::set_integer_value_field(Some(event), CGEventField::MouseEventClickState, 1);
    }
    // Last, since they may have begun again. Then the engine waits for their next pause.
    if touch::still() < quirks::PAUSED || clock::left(until) < quirks::CLICKS * 3 || !front::has(s.pid) {
        return Err(No::Changed);
    }
    let hand = touch::pointer();
    touch::by_us(|| {
        for event in [&moved, &down, &up] {
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(event));
            // Put back at once, the pointer went there after all. Not cut short: the button has to come up again.
            pause(quirks::CLICKS, clock::now() + quirks::CLICKS);
        }
        // If it is elsewhere, they have moved it. macOS may have rounded where it went.
        let now = touch::pointer();
        if (now.x - at.x).abs() <= 1.0 && (now.y - at.y).abs() <= 1.0 {
            CGWarpMouseCursorPosition(hand);
        }
    });
    // One with a tick shows whether it took it.
    Ok(if c.tick.is_some() || is_on(s, el, until) { Answer::Told } else { Answer::Shown })
}
