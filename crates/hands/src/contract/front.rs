//! Who is in front: by the platform's word, which has to be the system's, and by the stage's own.

use std::time::Duration;

use engine::Limits;

use super::{Checked, Result, Stage, act, app, control, ensure, heard, permit, until, view};
use crate::{Action, Answer, Chord, LONGEST_CALL, Menu, Permit, SETTLES, Scope, Ticket, Trouble, Who};

/// How long the front may take to go back. Our own limit, and a little that is the machine's doing.
const RETURN: Duration = Duration::from_millis(350);

/// The person's app, which has to be another than the form.
fn behind_another(s: &dyn Stage) -> Checked<u64> {
    let form = app(s)?.run;
    let front = s.hands().person().front;
    let theirs = front.app.filter(|a| *a != form).ok_or("the form should start behind another app")?;
    ensure(front.theirs == Some(theirs), || format!("nothing is borrowed yet, and it says {front:?}"))?;
    ensure(s.front() == Some(theirs), || format!("it says {front:?}, and it is {:?}", s.front()))?;
    Ok(theirs)
}

/// Waits until this app is in front, by the platform's word and by the stage's.
fn front_is(s: &dyn Stage, run: u64, what: &str, within: Duration) -> Result {
    let (h, form) = (s.hands(), app(s)?);
    let from = h.now();
    loop {
        let (says, is) = (h.person().front.app, s.front());
        let took = h.now().since(from);
        ensure(took <= within, || {
            format!("{what}: after {took:?} the platform says {says:?}, and it is {is:?}, not {run}")
        })?;
        if says == Some(run) && is == Some(run) {
            return Ok(());
        }
        h.events(&form, h.now() + Duration::from_millis(5));
    }
}

pub(super) fn fronts(s: &dyn Stage) -> Result {
    let (h, app) = (s.hands(), app(s)?);
    behind_another(s)?;
    let save = h
        .menu(&app, Menu::Keys(&Chord::parse("cmd+s")?), h.now() + LONGEST_CALL)
        .map_err(|e| format!("{e:?}"))?;
    let item = save.into_iter().next().ok_or("no Save")?;
    let permit = match h.act(permit(s, Action::Menu(item))?, h.now() + LONGEST_CALL) {
        Err(Trouble::NeedsFront(unused)) => unused,
        // Some platforms can choose it from behind, and that is better.
        Ok(answer) => {
            return ensure(answer != Answer::Handled || s.told().contains(&"Save".to_owned()), || {
                "not told".into()
            });
        }
        other => return Err(format!("behind another app: {other:?}")),
    };
    ensure(!s.told().contains(&"Save".to_owned()), || "it says it needs the front, and did it".to_owned())?;
    let done = lent(s, permit)?;
    heard(s, done, "Save")
}

/// Does this with the front lent, as the engine does it: only in the time that it has for that, and the window is read
/// before each try. Then the front goes back, whatever became of it.
pub(super) fn lent(s: &dyn Stage, mut permit: Permit) -> Checked<(Answer, Ticket)> {
    let (h, app) = (s.hands(), app(s)?);
    let theirs = behind_another(s)?;
    let (ticket, forward) = (permit.ticket(), super::permit(s, Action::Front)?);
    let from = h.now();
    let time = Limits::default().in_front();
    let last = from + time + h.silence().min(Limits::default().borrow);
    let done = h.act(forward, last).and_then(|_| {
        let end = last.min(h.now() + time);
        loop {
            h.read(&app, Scope::Visible, end)?;
            match h.act(permit, end) {
                Err(Trouble::NeedsFront(unused)) if h.now() < end => permit = unused,
                done => return done,
            }
            h.events(&app, end.min(h.now() + Duration::from_millis(10)));
        }
    });
    let took = h.now().since(from);
    h.give_back();
    front_is(s, theirs, "giving the front back", RETURN)?;
    done.map(|answer| (answer, ticket)).map_err(|e| format!("in front for {took:?}: {e:?}"))
}

pub(super) fn gives_back(s: &dyn Stage) -> Result {
    let (h, app) = (s.hands(), app(s)?);
    let theirs = behind_another(s)?;
    // Whatever else is known, the form is never taken for the person's app.
    let named = |when: &str| {
        let front = h.person().front;
        ensure(front.theirs == Some(theirs), || {
            format!("{when}, the person's app is {theirs}, not {front:?}")
        })
    };
    let ticket = act(s, Action::Front)?.1;
    front_is(s, app.run, "coming forward", LONGEST_CALL)?;
    named("while it is borrowed")?;
    let by = h.person().front.by;
    ensure(by == Who::Us(ticket), || format!("we brought it forward, and it says {by:?}"))?;
    let nap = control(&view(s)?, "Nap")?;
    let _ = h.act(permit(s, Action::Press(nap))?, h.now() + Duration::from_millis(250));
    until(s, "the nap", |_| Ok(s.told().iter().any(|t| t == "Nap")))?;
    named("while it hangs")?;
    let from = h.now();
    h.give_back();
    let took = h.now().since(from);
    ensure(took <= RETURN, || format!("asking for the front to go back took {took:?}"))?;
    front_is(s, theirs, "giving the front back from an app that hangs", RETURN)?;
    named("after it is given back")?;
    let read = h.read(&app, Scope::Visible, h.now() + Duration::from_millis(250));
    ensure(matches!(read, Err(Trouble::Hung)), || format!("it had to hang meanwhile: {read:?}"))?;
    until(s, "the end of the nap", |_| Ok(h.read(&app, Scope::Visible, h.now() + LONGEST_CALL).is_ok()))?;
    // It may still do then what it was told before, such as come forward.
    front_is(s, theirs, "keeping the front once it is awake", RETURN)?;
    named("once it is awake")
}

/// The form comes forward though nobody asked it to. A system may not let it, and that is as good.
pub(super) fn rises(s: &dyn Stage) -> Result {
    let theirs = behind_another(s)?;
    let rise = control(&view(s)?, "Rise")?;
    act(s, Action::Press(rise))?;
    until(s, "the press", |_| Ok(s.told().iter().any(|t| t == "Rise")))?;
    let form = app(s)?;
    let end = s.hands().now() + SETTLES;
    while s.hands().now() < end {
        s.hands().events(&form, end.min(s.hands().now() + Duration::from_millis(10)));
        let front = s.hands().person().front;
        ensure(front.theirs == Some(theirs), || format!("the person's app is {theirs}, not {front:?}"))?;
    }
    front_is(s, theirs, "giving the front back from an app that came by itself", RETURN)
}
