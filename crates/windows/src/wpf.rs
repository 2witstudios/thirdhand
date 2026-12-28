//! Text fields of WPF. One that is bound to the app's data hands its text over only once the focus leaves it: set from
//! outside, it shows the new text, and its app saves the old. So the focus goes in first, and on to another control after.
//! Test: `app/windows/suite/bound.py`.

use engine::hands::{Answer, Moment, What};
use engine::view::Role;

use crate::read::Node;
use crate::session::Session;
use crate::{No, clock, ears, focus, quirks};

pub(crate) fn is_one(node: &Node) -> bool {
    // SAFETY: an ordinary call.
    unsafe { node.element.0.CurrentFrameworkId() }.is_ok_and(|f| f == "WPF")
}

/// Where the focus can go after this field: the next control of its window that does nothing by having it. Fields go before
/// buttons, where the next key would press something. The window itself never: that brings it forward, and tells the app nothing.
fn after(s: &Session, field: &Node) -> Option<Node> {
    let from = field.control.id.0;
    let mut all: Vec<&Node> =
        s.nodes.values().filter(|n| focus::same_window(n, field) && n.key != field.key).collect();
    all.retain(|n| {
        !n.control.disabled
            && !n.control.secure
            && (n.control.role.writes() || BY_FOCUS_NOTHING.contains(&n.control.role))
    });
    // Numbers are given in the order of the window.
    all.sort_by_key(|n| (!n.control.role.writes(), n.control.id.0 < from, n.control.id.0));
    // SAFETY: an ordinary call.
    let takes_it =
        |n: &&&Node| unsafe { n.element.0.CurrentIsKeyboardFocusable() }.is_ok_and(|b| b.as_bool());
    all.iter().find(takes_it).map(|n| (**n).clone())
}

/// A tab or a row is chosen by the focus alone.
const BY_FOCUS_NOTHING: [Role; 4] = [Role::Checkbox, Role::Radio, Role::Popup, Role::Button];

/// Sets a field by `set`, so that its app takes the text where that can be done. While the person is in the app, and where no
/// other control takes the focus, only the text is set, and the answer says that the app may not have it.
pub(crate) fn write(
    s: &Session,
    field: &Node,
    until: Moment,
    set: impl FnOnce() -> Result<Answer, No>,
) -> Result<Answer, No> {
    let limit = || quirks::LEAVES.min(clock::left(until));
    let next = after(s, field).filter(|_| !focus::is_theirs(field));
    let within = match next {
        Some(_) => match focus::older(field, limit()) {
            Err(No::THEIRS) => false,
            within => within?,
        },
        None => false,
    };
    let answer = set()?;
    // From here on the text is there, so nothing is "not done".
    let left = match next.filter(|_| within && answer == Answer::Shown) {
        Some(_) if focus::is_theirs(field) => Err(No::CAME),
        Some(next) => focus::older(&next, limit()),
        None => Ok(false),
    };
    if left == Err(No::CAME) {
        ears::tell(s.pid, What::KeyWent);
    }
    if left == Ok(true) {
        return Ok(answer);
    }
    ears::tell(s.pid, What::LeaveUnheard);
    // It was told to leave and hasn't come back: a message of the app's may be up.
    Ok(if within { Answer::Silent } else { answer })
}
