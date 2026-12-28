//! A real click, for what is on a page and takes no press. Chrome says yes to a press of such a control and does nothing
//! (`docs/mac.md`). A click goes to whatever lies under it, so it needs the front, and the person's pointer for a moment.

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

const COVERED: &str = "it takes only a real click, and something lies over it or it is off the screen";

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
    let aimed = s.aimed.take().is_some_and(|(id, at)| id == c.id && clock::now().since(at) < quirks::AIMED);
    if aimed && front::has(s.pid) {
        return click(s, c, el, until);
    }
    if matches!(c.role, Role::Radio | Role::Tab) {
        match perform(s, el, &["AXPress"], until) {
            Ok(Answer::Told) => {}
            Err(No::Cannot(_)) => return ask(s, c, el, until),
            other => return other,
        }
        // What refuses can say for a moment that it is on.
        ears::wait(until.min(clock::now() + quirks::TICK_LASTS), || None::<()>);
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
    let mut last = None;
    let end = until.min(clock::now() + quirks::SCROLLS);
    ears::wait(end, || {
        let now = el.middle(until).ok();
        (now.is_some() && std::mem::replace(&mut last, now) == now).then_some(())
    });
    aim(s, el, until)?;
    s.aimed = Some((c.id, clock::now()));
    Err(No::Front)
}

/// Its middle, if the app says that this is what lies there.
fn aim(s: &Session, el: &El, until: Moment) -> Result<CGPoint, No> {
    let at = el.middle(until)?;
    let mut found = s.app.at(at, until).ok();
    for _ in 0..quirks::DEEP {
        let Some(on) = found else { break };
        if on == *el {
            return Ok(at);
        }
        found = on.get("AXParent", until).ok().and_then(|up| up.element());
    }
    Err(No::Cannot(COVERED))
}

fn is_on(s: &mut Session, el: &El, until: Moment) -> bool {
    matches!(s.told(el, until), Ok(Some(now)) if now.tick == Some(Tick::On) || now.selected)
}

fn click(s: &mut Session, c: &Control, el: &El, until: Moment) -> Result<Answer, No> {
    let at = aim(s, el, until)?;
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
    // Of its own, so that what the person holds down isn't added, and it doesn't count as theirs.
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    let kinds = [CGEventType::MouseMoved, CGEventType::LeftMouseDown, CGEventType::LeftMouseUp];
    let made = kinds.map(|kind| CGEvent::new_mouse_event(source.as_deref(), kind, at, CGMouseButton::Left));
    let [Some(moved), Some(down), Some(up)] = made else { return Err(No::Cannot("macOS made no click")) };
    // Last, since they may have begun again. Then the engine waits for their next pause.
    if touch::still() < quirks::PAUSED || clock::left(until) < quirks::CLICKS || !front::has(s.pid) {
        return Err(No::Changed);
    }
    let hand = touch::pointer();
    for event in [&moved, &down, &up] {
        CGEvent::set_integer_value_field(Some(event), CGEventField::MouseEventClickState, 1);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(event));
    }
    ears::wait(until.min(clock::now() + quirks::CLICKS), || None::<()>);
    // If it is elsewhere, they have moved it.
    if touch::pointer() == at {
        CGWarpMouseCursorPosition(hand);
    }
    // One with a tick shows whether it took it.
    Ok(if c.tick.is_some() || is_on(s, el, until) { Answer::Told } else { Answer::Shown })
}
