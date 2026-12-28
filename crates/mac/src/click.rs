//! A real click, for what is on a page and takes no press. Chrome says yes to a press of such a control and does nothing
//! (`docs/mac.md`). A click goes to whatever lies under it, so it needs the front, and the person's pointer for a moment.

use std::time::Duration;

use engine::hands::{Answer, Moment};
use engine::view::{Control, Id, Role, Tick};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_core_graphics::{
    CGError, CGEvent, CGEventField, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
    CGGetDisplaysWithPoint, CGMouseButton, CGWarpMouseCursorPosition,
};

use crate::act::{No, perform};
use crate::ax::{El, Lost};
use crate::session::Session;
use crate::{clock, ears, front, quirks, touch, windows};

mod looks;
pub(crate) use looks::Open;
use looks::{Looks, Named, Next, middle};

const COVERED: &str = "it takes only a real click, and something lies over it or it is off the screen";
const UNKNOWN: &str = "it takes only a real click, and the page hasn't said in time whether something lies over it. Try again in a moment";
const TOO_SLOW: &str = "it takes only a real click, and by the time the app could come in front it wasn't sure any more that nothing lies over it. Try again in a moment";

/// What waits for the front to be clicked.
pub(crate) struct Aimed {
    id: Id,
    stands: CGRect,
    /// When the page last said that it lies there.
    at: Moment,
    /// It was too long ago once before.
    again: bool,
    /// When Chrome was first asked with the front.
    asked: Option<Moment>,
}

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
    if let Some(aimed) = s.aimed.take().filter(|a| a.id == c.id && front::has(s.pid)) {
        return click(s, c, el, &aimed, until);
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
    let stands = sure(s, el, until.min(clock::now() + quirks::SCROLLS))?;
    let again = s.aged.take() == Some(c.id);
    s.aimed = Some(Aimed { id: c.id, stands, at: clock::now(), again, asked: None });
    Err(No::Front)
}

/// Where it stands, once the page itself says that this is what lies in the middle of it.
fn sure(s: &mut Session, el: &El, until: Moment) -> Result<CGRect, No> {
    let from = clock::now();
    let (mut looks, around) = (Looks::new(s.open.count(from)), holders(el, until));
    loop {
        let stands = el.stands(until).ok();
        let next = stands.map(|at| looks.sees(at, named(s, el, &around, middle(at), until)));
        match (next, stands) {
            (Some(Next::Sure), Some(at)) => {
                clock::trace(&format!("the page named it after {:?}, {looks:?}", clock::now().since(from)));
                return Ok(at);
            }
            (Some(Next::Beside(at)), _) => drop(s.app.at(at, until)),
            _ => {}
        }
        if clock::left(until).is_zero() {
            clock::trace(&format!("the page didn't name it, {looks:?}"));
            s.open.after(&looks, clock::now());
            return Err(No::Cannot(if next.is_none() || looks.covered() { COVERED } else { UNKNOWN }));
        }
        pause(quirks::LOOKS_THERE, until);
    }
}

/// All that this is in.
fn holders(el: &El, until: Moment) -> Vec<El> {
    let up = |el: &El| el.get("AXParent", until).ok().and_then(|up| up.element());
    std::iter::successors(up(el), up).take(quirks::DEEP).collect()
}

/// What the app has at that place, as seen from this control.
fn named(s: &Session, el: &El, around: &[El], at: CGPoint, until: Moment) -> Named {
    let Ok(found) = s.app.at(at, until) else { return Named::Other };
    if around.contains(&found) {
        return Named::Around;
    }
    if found == *el || holders(&found, until).contains(el) { Named::Control } else { Named::Other }
}

/// Right before the front is asked for: `Changed` if what the page said is from too long ago. The second time in a row it is
/// refused, or a slow app would go round for ever.
pub(crate) fn still_sure(s: &mut Session) -> Result<(), No> {
    let Some(aimed) = &s.aimed else { return Ok(()) };
    let old = clock::now().since(aimed.at);
    clock::trace(&format!("the page named it {old:?} ago, and now the front is asked for"));
    let still = in_time(old, aimed.again);
    if still.is_err() {
        s.aged = s.aimed.take().map(|aimed| aimed.id).filter(|_| still == Err(No::Changed));
    }
    still
}

fn in_time(old: Duration, again: bool) -> Result<(), No> {
    match old < quirks::AGED {
        true => Ok(()),
        false if again => Err(No::Cannot(TOO_SLOW)),
        false => Err(No::Changed),
    }
}

/// Asks for what is to be clicked as soon as the app has the front. A page may lay something over it as it comes, and Chrome names that only
/// after it was asked. The answer now is an old one.
pub(crate) fn came(s: &mut Session, until: Moment) {
    if let Some(aimed) = &mut s.aimed {
        let _ = s.app.at(middle(aimed.stands), until);
        aimed.asked = Some(clock::now());
    }
}

fn pause(long: Duration, until: Moment) {
    ears::wait(until.min(clock::now() + long), || None::<()>);
}

fn is_on(s: &mut Session, el: &El, until: Moment) -> bool {
    matches!(s.told(el, until), Ok(Some(now)) if now.tick == Some(Tick::On) || now.selected)
}

fn click(s: &mut Session, c: &Control, el: &El, aimed: &Aimed, until: Moment) -> Result<Answer, No> {
    let (at, around) = (middle(aimed.stands), holders(el, until));
    // Before the last look, so that one is asked for again: the page may have changed since the app came.
    let _ = s.app.at(at, until);
    let from = clock::now();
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
    // As late as can be, so that the page has had time to answer.
    pause((quirks::LOOKS_THERE * 2).saturating_sub(clock::now().since(from)), until);
    let Some(asked) = aimed.asked.filter(|_| el.stands(until) == Ok(aimed.stands)) else {
        return Err(No::Changed);
    };
    let (last, now) = (named(s, el, &around, at, until), clock::now());
    clock::trace(&format!(
        "{last:?} right before the click, {:?} after the page named it and {:?} after it was asked in front",
        now.since(aimed.at),
        now.since(asked)
    ));
    match last {
        Named::Control => {}
        Named::Around => return Err(No::Changed),
        Named::Other => return Err(No::Cannot(COVERED)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_from_too_long_ago_doesnt_count_and_is_asked_for_again_only_once() {
        assert_eq!(in_time(quirks::AGED / 2, true), Ok(()));
        assert_eq!(in_time(quirks::AGED, false), Err(No::Changed));
        assert_eq!(in_time(quirks::AGED, true), Err(No::Cannot(TOO_SLOW)));
    }
}
