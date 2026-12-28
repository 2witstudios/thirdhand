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

use crate::act::No;
use crate::ax::{El, Lost};
use crate::session::Session;
use crate::{clock, ears, front, quirks, touch, windows};

mod says;
use says::{Named, Page, Unsure, beside, middle, says};

const COVERED: &str = "it takes only a real click, and something lies over it or it is off the screen";
const SILENT: &str = "it takes only a real click, and the page is busy: it hasn't said in time that nothing lies over it. Try again in a moment. If this comes again, something does";

/// What waits for the front to be clicked, and since when.
pub(crate) struct Aimed {
    id: Id,
    at: Moment,
    stands: CGRect,
    /// By which place beside it the page's word was told from a guess, if the app guesses.
    place: Option<usize>,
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

/// Clicks it, once the app has been lent the front for that. Until then nothing is sent to it, though some would take a press: a page that
/// is late answers that too once it was clicked, so a tab was used twice (Chrome on macOS 15, run 52227919888). One that only ever
/// goes on is looked at before each of the two, and left as it is if it is on.
pub(crate) fn act(s: &mut Session, c: &Control, el: &El, until: Moment) -> Result<Answer, No> {
    let aimed = s.aimed.take().filter(|a| a.id == c.id && clock::now().since(a.at) < quirks::AIMED);
    if matches!(c.role, Role::Radio | Role::Tab) && is_on(s, el, until) {
        return Ok(Answer::Told);
    }
    match aimed.filter(|_| front::has(s.pid)) {
        Some(aimed) => click(s, c, el, &aimed, until),
        None => ask(s, c, el, until),
    }
}

/// Brings it into view, and says that it needs the front. Not if a click wouldn't reach it even then.
fn ask(s: &mut Session, c: &Control, el: &El, until: Moment) -> Result<Answer, No> {
    let _ = el.perform("AXScrollToVisible", until);
    let place = aim(s, el, None, until.min(clock::now() + quirks::SCROLLS))?.1;
    let stands = el.stands(until)?;
    s.aimed = Some(Aimed { id: c.id, at: clock::now(), stands, place });
    Err(No::Front)
}

/// Just before the front is asked for. The page has answered this by the time it is there, so the app has it for less long.
pub(crate) fn ahead(s: &Session, until: Moment) {
    if let Some(Aimed { stands, place: Some(place), .. }) = &s.aimed {
        let _ = s.app.at(beside(*stands, *place), until);
    }
}

/// One control, as [`says`] asks about it.
struct Sees<'a> {
    s: &'a Session,
    el: &'a El,
    around: Vec<El>,
    until: Moment,
}

impl Page for Sees<'_> {
    fn stands(&mut self) -> Option<CGRect> {
        self.el.stands(self.until).ok()
    }

    fn names(&mut self, at: CGPoint) -> Named {
        let Ok(found) = self.s.app.at(at, self.until) else { return Named::Other };
        if self.around.contains(&found) {
            return Named::Around;
        }
        if found == *self.el || holders(&found, self.until).any(|up| up == *self.el) {
            return Named::Control;
        }
        Named::Other
    }

    fn wait(&mut self, long: Duration) -> bool {
        pause(long, self.until);
        !clock::left(self.until).is_zero()
    }
}

/// Its middle, if the app says that this is what lies there. One that guesses has to say it in a way that is no guess, and then the place that
/// told it is given too. Others get two looks, since the page can move under the first.
fn aim(s: &Session, el: &El, known: Option<usize>, until: Moment) -> Result<(CGPoint, Option<usize>), No> {
    let mut sees = Sees { s, el, around: holders(el, until).collect(), until };
    if s.wake.guesses() {
        let from = clock::now();
        let said = says(&mut sees, known);
        clock::trace(&format!(
            "the page said what lies there after {:?}: {said:?}",
            clock::now().since(from)
        ));
        return match said {
            Ok((at, place)) => Ok((at, Some(place))),
            Err(Unsure::Covered) => Err(No::Cannot(COVERED)),
            Err(Unsure::Silent) => Err(No::Cannot(SILENT)),
        };
    }
    let mut last = None;
    loop {
        let now = sees.stands().map(middle).filter(|at| sees.names(*at) == Named::Control);
        if let Some(at) = now.filter(|_| now == last) {
            return Ok((at, None));
        }
        last = now;
        if !sees.wait(quirks::LOOKS_THERE) {
            // It lay there when last asked, so it is only that there was no time to be sure.
            return Err(if last.is_some() { No::Changed } else { No::Cannot(COVERED) });
        }
    }
}

/// All that this is in.
fn holders(el: &El, until: Moment) -> impl Iterator<Item = El> {
    let up = move |el: &El| el.get("AXParent", until).ok().and_then(|up| up.element());
    std::iter::successors(up(el), up).take(quirks::DEEP)
}

fn pause(long: Duration, until: Moment) {
    ears::wait(until.min(clock::now() + long), || None::<()>);
}

fn is_on(s: &mut Session, el: &El, until: Moment) -> bool {
    matches!(s.told(el, until), Ok(Some(now)) if now.tick == Some(Tick::On) || now.selected)
}

fn click(s: &mut Session, c: &Control, el: &El, aimed: &Aimed, until: Moment) -> Result<Answer, No> {
    // The rest of the time is for the click itself.
    let looks = quirks::LOOKS_THERE * 4;
    let at = aim(s, el, aimed.place, until.min(clock::now() + looks))?.0;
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
