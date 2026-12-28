//! One thing done to one app, by the way the app itself hears of it. Nothing here opens a menu, and only [`click`] needs the
//! pointer.

use std::sync::mpsc::channel;

use engine::guard::Permit;
use engine::hands::{Action, Answer, Moment, Trouble};
use engine::view::{Control, Role};
use objc2_core_foundation::{CFBoolean, CFNumber, CFString, CFType};

use crate::ax::{El, Lost};
use crate::session::{self, Session};
use crate::walk::Wrote;
use crate::{click, clock, ears, front, keys, menus, popups, quirks, touch, windows};

/// Why something wasn't done. Nothing was asked of the app yet, or it said that it has no such thing: after that nobody
/// knows, and the answer is `Silent`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum No {
    Gone,
    Changed,
    Disabled,
    Front,
    Pause,
    Hung,
    NotAllowed,
    Cannot(&'static str),
}

impl No {
    /// The same in the words of the interface, which gives back a permit that can still be used.
    pub(crate) fn trouble(self, permit: Permit) -> Trouble {
        match self {
            No::Gone => Trouble::Gone,
            No::Changed => Trouble::Changed,
            No::Disabled => Trouble::Disabled,
            No::Front => Trouble::NeedsFront(permit),
            No::Pause => Trouble::NeedsPause(permit),
            No::Hung => Trouble::Hung,
            No::NotAllowed => session::trouble(Lost::Refused),
            No::Cannot(why) => Trouble::Cannot(why),
        }
    }
}

/// Before anything was done, an app that is late hangs.
impl From<Lost> for No {
    fn from(lost: Lost) -> No {
        match lost {
            Lost::Late => No::Hung,
            Lost::Gone => No::Gone,
            Lost::Refused => No::NotAllowed,
            Lost::Nothing | Lost::Unclear => No::Cannot("the app doesn't say what this is"),
        }
    }
}

const OPENS_A_MENU: &str = "it opens a menu, which would take the person's keyboard";

/// Does what the permit says.
pub(crate) fn act(s: &mut Session, permit: &Permit, until: Moment) -> Result<Answer, No> {
    s.listen(until);
    s.wrote(None);
    let began = clock::now();
    // Before it is done, since that can close it.
    let used = permit.action().control().filter(|_| !matches!(permit.action(), Action::Keys(..)));
    let window = used.map(|c| s.window_of(c, until));
    let number = window.as_ref().and_then(|w| w.as_ref().map(|(_, n)| *n));
    let own = used.zip(number).and_then(|(c, n)| s.own_field(c, n, until));
    let shuts = used.is_some_and(|c| s.may_shut_a_tab(c, until));
    s.holds_cursor(permit.action(), number, began, until);
    let done = carry_out(s, permit, until);
    if done.is_err() {
        s.not_done();
    }
    s.returns_cursor(false, until);
    if shuts {
        // Whatever became of it.
        s.closed();
    } else if let (Some(window), Ok(_)) = (window, &done) {
        s.used(window, own, began);
    }
    done
}

fn carry_out(s: &mut Session, permit: &Permit, until: Moment) -> Result<Answer, No> {
    match permit.action() {
        Action::Press(c) => press(s, c, until),
        Action::Open(c) => {
            let el = s.same(c, until)?;
            s.takes_no_keys(c, until)?;
            perform(s, &el, &["AXOpen"], until)
        }
        Action::Focus(c) => {
            let el = s.same(c, until)?;
            s.takes_no_keys(c, until)?;
            s.may_move_cursor()?;
            focus(&el, until)
        }
        Action::Write(c, text) => write(s, c, text, until),
        Action::Set(c, number) => set(&s.same(c, until)?, *number, until),
        Action::Unfold(c) => popups::unfold(s, c, permit.paused(), until),
        Action::Fold(c) => popups::fold(s, c, until),
        Action::Pick { of, option } => {
            s.takes_no_keys(of, until)?;
            popups::pick(s, of, option, until)
        }
        Action::Menu(item) => menus::choose(s, item, permit, until),
        Action::Keys(chord, at) => keys::press(s, chord, at.as_ref(), permit, until),
        // Done without these: nothing may be running yet, and the person can begin again while the app is asked things.
        Action::Front | Action::Start(_) => Err(No::Gone),
    }
}

/// Lends the app the front. Whether it has it is for macOS to say. Not if the person did anything since the engine saw that
/// they pause, which was just before `began`: what they type now would go to this app.
pub(crate) fn lend(pid: i32, permit: &Permit, began: Moment, until: Moment) -> Result<Answer, No> {
    if let Some(why) = front::nobody_can_come(until) {
        return Err(No::Cannot(why));
    }
    let run = u64::try_from(pid).map_err(|_| No::Gone)?;
    // All that takes a moment comes before the look at the person's hands.
    front::prepare(run);
    let since = clock::now().since(began);
    if touch::still() < since || clock::left(until).is_zero() {
        clock::trace("the front: not asked for, the person has begun again or the time is over");
        windows::forget();
        return Err(No::Changed);
    }
    if front::lend(run, permit.ticket(), until) { Ok(Answer::Shown) } else { Err(No::Hung) }
}

fn press(s: &mut Session, c: &Control, until: Moment) -> Result<Answer, No> {
    let el = s.same(c, until)?;
    if c.pastes()
        && let Some(at) = s.agents_cursor(until)?
    {
        s.brings_cursor(at, until)?;
    }
    match c.role {
        // An app's own list. On a page such a thing is mostly a button that brings up more of the page.
        Role::Popup | Role::MenuButton if !c.place.is_page() || s.is_browsers_list(&el, until)? => {
            Err(No::Cannot(OPENS_A_MENU))
        }
        // Pressing one can open it, and only choosing it was judged.
        Role::Row => {
            give(&el, "AXSelected", CFBoolean::new(true), "this row can't be selected from behind", until)
        }
        _ if click::is_needed(&el, c, until)? => click::act(s, c, &el, until),
        _ => {
            s.takes_no_keys(c, until)?;
            perform(s, &el, &["AXPress", "AXPick"], until)
        }
    }
}

/// Has it do the first of these that it offers. An app that opens a dialog may answer only when that closes, so
/// another thread asks, and this one goes on once a window has opened.
pub(crate) fn perform(
    s: &Session,
    el: &El,
    actions: &'static [&'static str],
    until: Moment,
) -> Result<Answer, No> {
    let (tell, told) = channel();
    let (its, before) = (el.clone(), s.ears.opened());
    std::thread::spawn(move || {
        let done = actions.iter().map(|a| its.perform(a, until)).find(|done| *done != Err(Lost::Nothing));
        let _ = tell.send(done.unwrap_or(Err(Lost::Nothing)));
        ears::ring();
    });
    let mut done = None;
    let mut answered = || {
        done = done.or_else(|| told.try_recv().ok());
        done
    };
    let opened = || s.ears.opened() > before;
    ears::wait(until, || (answered().is_some() || opened()).then_some(()));
    if opened() {
        ears::wait(until.min(clock::now() + quirks::DIALOG), &mut answered);
    }
    match done {
        Some(Ok(())) => Ok(Answer::Told),
        // It has no such action, so nothing was done.
        Some(Err(Lost::Nothing)) => Err(No::Cannot("it offers no way to do that from behind")),
        // A window opened in the meantime, which another part of the app could have done.
        None if opened() => Ok(Answer::Shown),
        // It was asked. A button that closes its own window is gone when its app wants to say that it is done.
        Some(Err(lost @ Lost::Refused)) => Err(lost.into()),
        Some(Err(Lost::Late | Lost::Gone | Lost::Unclear)) | None => Ok(Answer::Silent),
    }
}

/// Gives it another value for this, if it takes one. Whatever it says after that, it may have done it.
fn give(el: &El, name: &'static str, to: &CFType, no: &'static str, until: Moment) -> Result<Answer, No> {
    if !el.takes(name, until)? {
        return Err(No::Cannot(no));
    }
    Ok(if el.set(name, to, until).is_ok() { Answer::Shown } else { Answer::Silent })
}

fn focus(el: &El, until: Moment) -> Result<Answer, No> {
    give(el, "AXFocused", CFBoolean::new(true), "it doesn't take the cursor", until)
}

fn write(s: &mut Session, c: &Control, text: &str, until: Moment) -> Result<Answer, No> {
    let el = s.same(c, until)?;
    if c.secure {
        return Err(No::Cannot("it holds a password"));
    }
    // Before the cursor is moved into it.
    if !el.takes("AXValue", until)? {
        return Err(No::Cannot("it takes no text from behind"));
    }
    s.takes_no_keys(c, until)?;
    // Some tell their app of a text only if they have the cursor. One that doesn't take it may still take the text. A page in Chrome is told all the
    // same (macOS 15 and 26, run 52200044554), so there the person's cursor stays where it is.
    let stays = s.in_theirs() && c.place.is_page() && s.is_chromium();
    if !stays {
        s.may_move_cursor()?;
    }
    if stays {
        s.aims(&el, text);
    } else if el.set("AXFocused", CFBoolean::new(true), until) == Err(Lost::Late) {
        return Ok(Answer::Silent);
    }
    let done = el.set("AXValue", &CFString::from_str(text), until);
    s.wrote(Some(Wrote { field: c.id, text: text.to_owned() }));
    Ok(if done.is_ok() { Answer::Shown } else { Answer::Silent })
}

/// Sets it outright if the app lets us, and steps there otherwise.
fn set(el: &El, want: f64, until: Moment) -> Result<Answer, No> {
    let ask = |name| el.get(name, until).ok().and_then(|v| v.number());
    if let (Some(least), Some(most)) = (ask("AXMinValue"), ask("AXMaxValue"))
        && least < most
        && !(least..=most).contains(&want)
    {
        return Err(No::Cannot("that number is outside its range"));
    }
    let now = || ask("AXValue");
    // Whether anything was asked of it, and whether it is known what became of that.
    let (mut asked, mut known) = (false, true);
    if el.takes("AXValue", until)? {
        let outright = el.set("AXValue", &CFNumber::new_f64(want), until);
        if let Err(lost @ Lost::Refused) = outright {
            return Err(lost.into());
        }
        if matches!(outright, Err(Lost::Late | Lost::Gone)) {
            return Ok(Answer::Silent);
        }
        (asked, known) = (true, outright.is_ok());
    }
    let mut at = now();
    while let Some(was) = at.filter(|at| *at != want) {
        let up = want > was;
        match el.perform(if up { "AXIncrement" } else { "AXDecrement" }, until) {
            Ok(()) => known = true,
            Err(Lost::Nothing) if !asked => return Err(No::Cannot("it takes no number from behind")),
            Err(lost @ Lost::Refused) if !asked => return Err(lost.into()),
            Err(Lost::Nothing) => break,
            Err(_) => return Ok(Answer::Silent),
        }
        asked = true;
        at = ears::wait(until, || now().filter(|at| *at != was));
        // It didn't move, or steps too far to land there. Whoever reads it next sees where it stopped.
        if at.is_none_or(|at| if up { at > want } else { at < want }) {
            break;
        }
    }
    Ok(if known || at == Some(want) { Answer::Shown } else { Answer::Silent })
}
