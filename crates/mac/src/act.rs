//! One thing done to one app, by the way the app itself hears of it. Nothing here opens a menu, and only [`click`] needs the
//! pointer.

use std::sync::mpsc::channel;

use engine::chord::Chord;
use engine::guard::Permit;
use engine::hands::{Action, Answer, Moment, Trouble, What};
use engine::view::{Control, Role};
use objc2_core_foundation::{CFBoolean, CFNumber, CFString, CFType};

use crate::ax::{El, Lost};
use crate::panels::{self, Sent};
use crate::session::{self, Session};
use crate::walk::Wrote;
use crate::{click, clock, ears, front, keys, menus, popups, quirks, sight, touch, windows};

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

pub(crate) const OPENS_A_MENU: &str = "it opens a menu, which would take the person's keyboard";

/// Does what the permit says.
pub(crate) fn act(s: &mut Session, permit: &Permit, until: Moment) -> Result<Answer, No> {
    s.listen(until);
    s.wrote(None);
    // First, as it can wait for a window, and one can be covered meanwhile.
    let on = permit.action().control().filter(|c| c.in_page()).and_then(|c| s.kept.el(c.id));
    s.files.still(permit.action(), on, until)?;
    if !matches!(permit.action(), Action::Fold(_)) {
        let window = s.drawn.still(permit.action().control(), until)?;
        sight::steps(window.filter(|_| leads_on(permit.action())));
    }
    // "Cancel" takes a file's name as far as the person has written it (Safari on 26, run 52535580441).
    let own =
        matches!(permit.action(), Action::Fold(_) | Action::Focus(_) | Action::Write(..) | Action::Keys(..));
    if !own && permit.action().control().is_some_and(|c| !c.in_page()) {
        panels::may_leave(s, false, until)?;
    }
    let done = match permit.action() {
        Action::Press(c) => press(s, c, until),
        Action::Open(c) => {
            let el = s.same(c, until)?;
            if !c.in_page() {
                panels::may_go(s, Some(&el), false, Sent::Other, until)?;
            }
            perform(s, &el, &["AXOpen"], until)
        }
        Action::Focus(c) => {
            let el = s.same(c, until)?;
            takes_text(s, c, &el, until)?;
            focus(&el, until)
        }
        Action::Write(c, text) => write(s, c, text, until),
        Action::Set(c, number) => set(&s.same(c, until)?, *number, until),
        Action::Unfold(c) => popups::unfold(s, c, permit.paused(), until),
        Action::Fold(c) => popups::fold(s, c, until),
        Action::Pick { of, option } => popups::pick(s, of, option, until),
        Action::Menu(item) => menus::choose(s, item, until),
        Action::Keys(chord, at) => keys::press(s, chord, at.as_ref(), until),
        // Done without these: nothing may be running yet, and the person can begin again while the app is asked things.
        Action::Front | Action::Start(_) => Err(No::Gone),
    };
    if done.is_ok() {
        s.files.asked.after(permit.action());
    }
    done
}

/// Whether another page that comes now comes by this step. Of a button in the browser's own bars nobody knows whether it goes Back, nor of a
/// menu's item or any key but Return. A page's own way back is known by the page that comes.
fn leads_on(action: &Action) -> bool {
    match action {
        Action::Press(c) => c.in_page(),
        Action::Keys(key, Some(at)) => {
            *key == Chord { key: "return".into(), ..Chord::default() } && (at.in_page() || at.role.writes())
        }
        _ => false,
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
    let el = match s.same(c, until) {
        Err(No::Disabled) if s.files.opens(c.id) => return Err(No::Front),
        same => same?,
    };
    // An app's own list. On a page such a thing is mostly a button that brings up more of the page, and a page can call
    // the browser's own list something else.
    let page = c.place.is_page();
    if !page && matches!(c.role, Role::Popup | Role::MenuButton) || page && s.is_browsers_list(&el, until)? {
        return Err(No::Cannot(OPENS_A_MENU));
    }
    match c.role {
        // Pressing one can open it, and only choosing it was judged.
        Role::Row => match s.files.select(c.id, &el, until)? {
            Some(done) => Ok(done),
            None => {
                give(&el, "AXSelected", CFBoolean::new(true), "this row can't be selected from behind", until)
            }
        },
        _ if click::is_needed(&el, c, until)? => click::act(s, c, &el, until),
        _ => perform(s, &el, &["AXPress", "AXPick"], until),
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
    became(done, opened())
}

/// What is known of it, by what the app answered, and whether a window opened meanwhile.
fn became(done: Option<Result<(), Lost>>, opened: bool) -> Result<Answer, No> {
    match done {
        Some(Ok(())) => Ok(Answer::Told),
        // It has no such action, so nothing was done.
        Some(Err(Lost::Nothing)) => Err(No::Cannot("it offers no way to do that from behind")),
        // A window opened in the meantime, which another part of the app could have done.
        None if opened => Ok(Answer::Shown),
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

/// Nothing of a page is a file's name, whatever is open over it. Asked last, as it takes the cursor from what has it.
fn takes_text(s: &Session, c: &Control, el: &El, until: Moment) -> Result<(), No> {
    if c.in_page() {
        return Ok(());
    }
    panels::may_go(s, Some(el), false, Sent::Text, until)?;
    panels::may_leave(s, true, until)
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
    takes_text(s, c, &el, until)?;
    // Some tell their app of a text only if they have the cursor. One that doesn't take it may still take the text.
    if el.set("AXFocused", CFBoolean::new(true), until) == Err(Lost::Late) {
        return Ok(Answer::Silent);
    }
    let done = el.set("AXValue", &CFString::from_str(text), until);
    s.wrote(Some(Wrote { field: c.id, text: text.to_owned() }));
    // Many a field of AppKit's hands its text over only once it is left, and this one isn't. Pages weren't measured.
    if !c.in_page() {
        s.ears.tell(What::LeaveUnheard);
    }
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

#[cfg(test)]
#[path = "../tests/unit/act.rs"]
mod tests;
