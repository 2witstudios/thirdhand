//! What has to be over on time, though the app hangs. The form does, for its "Nap".

use std::time::Duration;

use super::{Result, Stage, app, control, ensure, permit, until, view};
use crate::{Action, LONGEST_CALL, Menu, Scope, Trouble};

pub(super) fn hangs(s: &dyn Stage) -> Result {
    let (h, app) = (s.hands(), app(s)?);
    let nap = control(&view(s)?, "Nap")?;
    let limit = Duration::from_millis(250);
    let _ = h.act(permit(s, Action::Press(nap))?, h.now() + limit);
    until(s, "the nap", |_| Ok(s.told().iter().any(|t| t == "Nap")))?;
    let from = h.now();
    let read = h.read(&app, Scope::Visible, from + limit);
    let took = h.now().since(from);
    ensure(matches!(read, Err(Trouble::Hung)), || format!("it hangs, and was read: {read:?}"))?;
    // A little over is the machine's doing.
    let over = limit + Duration::from_millis(100);
    ensure(took <= over, || format!("reading: {limit:?} became {took:?}"))?;
    let from = h.now();
    // Its menus may be known without asking it.
    let _ = h.menu(&app, Menu::Under(&["File".into()]), from + limit);
    let took = h.now().since(from);
    ensure(took <= over, || format!("its menus: {limit:?} became {took:?}"))?;
    until(s, "the end of the nap", |_| Ok(h.read(&app, Scope::Visible, h.now() + LONGEST_CALL).is_ok()))
}
