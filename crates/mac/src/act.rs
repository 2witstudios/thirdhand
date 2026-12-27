//! One thing done to one app, by the way the app itself hears of it. Nothing here needs the pointer, and
//! nothing opens a menu.

use std::sync::mpsc::channel;

use engine::guard::Permit;
use engine::hands::{Action, Answer, Moment, Trouble};
use engine::view::{Control, Role};
use objc2_core_foundation::{CFBoolean, CFNumber, CFString};

use crate::ax::{El, Lost};
use crate::session::Session;
use crate::{clock, ears, front, keys, menus, popups, quirks};

/// Why something wasn't done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum No {
    Gone,
    Changed,
    Disabled,
    Front,
    Hung,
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
            No::Hung => Trouble::Hung,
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
            Lost::Nothing | Lost::Unclear => No::Cannot("the app doesn't say what this is"),
        }
    }
}

const OPENS_A_MENU: &str = "it opens a menu, which would take the person's keyboard";

/// Does what the permit says.
pub(crate) fn act(s: &mut Session, permit: &Permit, until: Moment) -> Result<Answer, No> {
    s.listen(until);
    match permit.action() {
        Action::Press(c) => press(s, c, until),
        Action::Open(c) => {
            let el = s.same(c, until)?;
            perform(s, &el, &["AXOpen"], until)
        }
        Action::Focus(c) => focus(&s.same(c, until)?, until),
        Action::Write(c, text) => write(s, c, text, until),
        Action::Set(c, number) => set(&s.same(c, until)?, *number, until),
        Action::Unfold(c) => popups::unfold(s, c, until),
        Action::Fold(c) => popups::fold(s, c, until),
        Action::Pick { of, option } => popups::pick(s, of, option, until),
        Action::Menu(item) => menus::choose(s, item, until),
        Action::Keys(chord, at) => keys::press(s, chord, at.as_ref(), until),
        Action::Front => lend(s.pid, permit, until),
        // Done without a session, since nothing may be running yet.
        Action::Start(_) => Err(No::Gone),
    }
}

/// Lends the app the front. Whether it has it is for macOS to say.
fn lend(pid: i32, permit: &Permit, until: Moment) -> Result<Answer, No> {
    if let Some(why) = front::nobody_can_come(until) {
        return Err(No::Cannot(why));
    }
    let run = u64::try_from(pid).map_err(|_| No::Gone)?;
    if front::lend(run, permit.ticket(), until) { Ok(Answer::Shown) } else { Err(No::Hung) }
}

fn press(s: &mut Session, c: &Control, until: Moment) -> Result<Answer, No> {
    let el = s.same(c, until)?;
    match c.role {
        // An app's own list. On a page such a thing is mostly a button that brings up more of the page.
        Role::Popup | Role::MenuButton if !c.place.is_page() || s.is_browsers_list(&el, until)? => {
            Err(No::Cannot(OPENS_A_MENU))
        }
        // Pressing one can open it, and only choosing it was judged.
        Role::Row => {
            given(el.set("AXSelected", CFBoolean::new(true), until), "this row can't be selected from behind")
        }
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
    match done {
        Some(Ok(())) => Ok(Answer::Told),
        Some(Err(Lost::Gone)) => Err(No::Gone),
        Some(Err(Lost::Nothing)) => Err(No::Cannot("it offers no way to do that from behind")),
        Some(Err(Lost::Unclear)) => Err(No::Cannot("the app refused")),
        // A window opened in the meantime, which another part of the app could have done.
        None if opened() => Ok(Answer::Shown),
        Some(Err(Lost::Late)) | None => Ok(Answer::Silent),
    }
}

/// What to say once the control was given something, or not.
fn given(done: Result<(), Lost>, no: &'static str) -> Result<Answer, No> {
    match done {
        Ok(()) => Ok(Answer::Shown),
        Err(Lost::Late) => Ok(Answer::Silent),
        Err(Lost::Gone) => Err(No::Gone),
        Err(_) => Err(No::Cannot(no)),
    }
}

fn focus(el: &El, until: Moment) -> Result<Answer, No> {
    given(el.set("AXFocused", CFBoolean::new(true), until), "it doesn't take the cursor")
}

fn write(s: &mut Session, c: &Control, text: &str, until: Moment) -> Result<Answer, No> {
    let el = s.same(c, until)?;
    if c.secure {
        return Err(No::Cannot("it holds a password"));
    }
    // Some tell their app of a text only if they have the cursor. One that doesn't take it may still take the text.
    if el.set("AXFocused", CFBoolean::new(true), until) == Err(Lost::Late) {
        return Err(No::Hung);
    }
    given(el.set("AXValue", &CFString::from_str(text), until), "it takes no text from behind")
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
    let outright = el.set("AXValue", &CFNumber::new_f64(want), until);
    let mut at = now();
    if matches!(outright, Err(Lost::Late | Lost::Gone)) {
        return given(outright, "");
    }
    let mut stepped = false;
    while let Some(was) = at.filter(|at| *at != want) {
        let up = want > was;
        match el.perform(if up { "AXIncrement" } else { "AXDecrement" }, until) {
            Ok(()) => {}
            Err(Lost::Late) => return Ok(Answer::Silent),
            Err(_) if stepped => break,
            Err(_) => return Err(No::Cannot("it takes no number from behind")),
        }
        stepped = true;
        at = ears::wait(until, || now().filter(|at| *at != was));
        // It didn't move, or steps too far to land there. Whoever reads it next sees where it stopped.
        if at.is_none_or(|at| if up { at > want } else { at < want }) {
            break;
        }
    }
    Ok(Answer::Shown)
}
