//! What stands close to a control. Only for what couldn't be read: that is taken for a warning where any deed is at
//! "never", and one far away on a long page can't be meant for every button there. What was read counts from anywhere.

use crate::draft::unreadable;
use crate::price::part;
use crate::view::{Control, Role, View};

/// This many things before it, and as many after it.
const CLOSE: usize = 5;

/// Whether something that couldn't be read stands close to it: a few things before or after it, in its own row or group,
/// or anywhere in its dialog. A window that wasn't read whole counts where reading ended as close as that. `picture`: a
/// picture, and otherwise a text or a box.
pub(crate) fn unread(view: &View, around: &[Control], c: &Control, picture: bool) -> bool {
    let hidden = |all: &[Control]| all.iter().any(|o| o.id != c.id && unreadable(o, picture));
    let cut = view.cut && !picture;
    if let Some(dialog) = view.dialog(c.id) {
        return cut || hidden(dialog);
    }
    let Some(at) = view.controls.iter().position(|o| o.id == c.id) else { return cut || hidden(around) };
    let to = view.controls.len().min(at + CLOSE + 1);
    let own = part(view, around, c);
    let own = if own.first().is_some_and(|f| matches!(f.role, Role::Row | Role::Group)) { own } else { &[] };
    let last =
        |all: &[Control]| all.last().is_some_and(|l| view.controls.last().is_some_and(|v| v.id == l.id));
    hidden(&view.controls[at.saturating_sub(CLOSE)..to])
        || hidden(own)
        || cut && (at + CLOSE >= view.controls.len() || last(own))
}
