//! What was done once isn't done again. After an error an agent does it another way, so an error is only for
//! what certainly did nothing. The form's "Shut" is gone by the time it could answer.

use std::time::Duration;

use super::{Result, Stage, app, control, ensure, permit, view};
use crate::{Action, LONGEST_CALL};

pub(super) fn said_as_it_is(s: &dyn Stage) -> Result {
    let (h, app) = (s.hands(), app(s)?);
    let shut = control(&view(s)?, "Shut")?;
    let again = permit(s, Action::Press(shut.clone()))?;
    let done = h.act(permit(s, Action::Press(shut))?, h.now() + LONGEST_CALL);
    let times = || s.told().iter().filter(|t| *t == "Shut").count();
    // The form can't be asked any more, so its events only pass the time.
    let end = h.now() + Duration::from_secs(3);
    while times() == 0 && h.now() < end {
        h.events(&app, h.now() + Duration::from_millis(50));
    }
    ensure(times() == 1, || format!("it was told {} times, and the answer was {done:?}", times()))?;
    ensure(done.is_ok(), || format!("it was done, and the answer says that nothing was: {done:?}"))?;
    let used = h.act(again, h.now() + LONGEST_CALL);
    ensure(used.is_err() && times() == 1, || format!("pressed what is gone: {used:?}"))
}
