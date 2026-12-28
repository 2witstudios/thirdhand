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

/// Sets a field by `set`, so that its app takes the text where that can be done. The focus goes in first, then on to another
/// control, and back in: a key that comes next is meant for this field. While the person is in the app, and where no other
/// control takes the focus, the answer says that the app may not have the text.
pub(crate) fn write(
    s: &mut Session,
    field: &Node,
    until: Moment,
    set: impl FnOnce() -> Result<Answer, No>,
) -> Result<Answer, No> {
    let limit = || quirks::LEAVES.min(clock::left(until));
    let within = match focus::is_theirs(field) {
        true => Err(No::THEIRS),
        false => focus::older(field, limit()),
    };
    if within == Err(No::CAME) {
        return Err(No::CAME);
    }
    let answer = set()?;
    // From here on the text is there, so nothing is "not done". And nothing more is done once the person came.
    let step = |to: &Node| if focus::is_theirs(field) { Err(No::CAME) } else { focus::older(to, limit()) };
    let next = after(s, field).filter(|_| within == Ok(true) && answer == Answer::Shown);
    let left = next.as_ref().map(step);
    let back = if left == Some(Ok(true)) { step(field) } else { Ok(false) };
    if [left, Some(back)].contains(&Some(Err(No::CAME))) {
        ears::tell(s.pid, What::KeyWent);
    }
    s.strayed = !focus::is_on(field);
    if left == Some(Ok(true)) {
        return Ok(answer);
    }
    ears::tell(s.pid, What::LeaveUnheard);
    // It was told to leave and hasn't come back: a message of the app's may be up.
    Ok(if left.is_some() { Answer::Silent } else { answer })
}
