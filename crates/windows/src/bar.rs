//! Which of a browser's own fields has the cursor: the address bar, the one that finds in the page, and whatever else is not in the
//! page. The rule when a key may go there is the engine's [`Claim`](engine::claims::Claim).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::channel;

use engine::claims::Own;
use engine::hands::{Action, Moment};
use engine::record::Who;
use engine::view::Control;
use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetWindow};

use crate::claim::number;
use crate::session::Session;
use crate::uia::{self, Cursor};
use crate::{No, clock, desk, front};

/// While a page asks something, a browser tells none of its tabs, so nobody can say whose tab asks. Return and Escape answer blindly:
/// "Delete this?" can be the person's.
pub(crate) const ASKS: &str = "No key was sent: the browser doesn't say which of its tabs is up, as while a page asks something. If it does, click the button there by its name, or type into its field. Else look again.";

pub(crate) const LOST: &str = "No key was sent, as apps like this one, a browser or one built on Chromium, lose nearly every one while the person is in another app. What works there: click the button or link by its name, type into the field, choose in the list.";

/// Whether a key would be lost there, so that nothing is lent for it. In front by itself the app stays there and gets each one. Chrome,
/// Edge and Electron, which have windows of this class, lose nearly all if the front goes back right after the key, and WebView2 none.
/// Goes when the front stays until the page has the key, without costing the person one of theirs. Test: `bar.py`, `chromium.py`.
pub(crate) fn loses(s: &Session, at: Option<&Control>) -> bool {
    let front = front::known();
    let lent = matches!(front.by, Who::Us(_)) && front.theirs != front.app;
    (lent || !s.in_front())
        && at.is_none_or(Control::in_page)
        && s.in_order().first().is_some_and(|w| crate::apps::runs(w.pid, &["chrome", "msedge"]))
}

fn browser(window: isize) -> bool {
    desk::class(window).starts_with("Chrome_WidgetWin")
}

fn own(window: isize, field: &[i32]) -> Own {
    let mut all = DefaultHasher::new();
    field.hash(&mut all);
    Own { window: number(window), within: window as u64, field: all.finish() }
}

/// The browser's own that an action uses, if it is one.
pub(crate) fn used(s: &Session, action: &Action) -> Option<Own> {
    let node = s.nodes.get(&action.control()?.id).filter(|n| !n.control.in_page())?;
    let window = desk::root(node.host);
    browser(window).then(|| own(window, &node.element.number_in_system()))
}

/// Whether what the agent sends may go to what has the cursor in this window, which is in front. Asked of Windows, as a page says that
/// a field of its own has the focus also while the address bar does. Gives the browser's own field that has it.
pub(crate) fn may(s: &mut Session, window: isize, until: Moment) -> Result<Option<Own>, No> {
    if !browser(window) {
        return Ok(None);
    }
    // SAFETY: takes a handle; one that is gone has no owner.
    let owner = unsafe { GetWindow(desk::at(window), GW_OWNER) }.map_or(0, |o| o.0 as isize);
    if browser(owner) && !s.tabs().contains_key(&owner) {
        return Err(No::Cannot(ASKS));
    }
    let at = cursor(until).ok_or(No::UNTOLD)?;
    let own = (!at.in_page).then(|| own(window, &at.number));
    own.map_or(Ok(()), |field| s.facts.may_in(field))?;
    Ok(own)
}

/// Asked on another thread: a browser can stop answering halfway.
fn cursor(until: Moment) -> Option<Cursor> {
    let (tell, told) = channel();
    std::thread::spawn(move || tell.send(uia::cursor()));
    told.recv_timeout(clock::left(until)).ok()?
}
