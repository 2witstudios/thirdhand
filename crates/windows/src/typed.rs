//! Text fields of WPF and Windows Forms. One that is bound to the app's data hands its text over only once the focus leaves
//! it: set from outside, it shows the new text, and its app saves the old. So the focus goes in first, and on to another
//! control after. Test: `app/windows/suite/bound.py`.

use engine::hands::{Answer, Moment, What};
use engine::view::Role;

use crate::read::Node;
use crate::session::Session;
use crate::{No, classic, clock, ears, focus, quirks};

/// For measuring only: leaves one part out.
fn without(part: &str) -> bool {
    std::env::var("THIRDHAND_WITHOUT").is_ok_and(|p| p == part)
}

/// Whether its toolkit has such fields.
pub(crate) fn is_one(node: &Node) -> bool {
    // SAFETY: an ordinary call.
    let wpf = || unsafe { node.element.0.CurrentFrameworkId() }.is_ok_and(|f| f == "WPF");
    if node.window == 0 { wpf() } else { classic::in_forms(node.window) }
}

/// Where the focus can go after this field: the next control of its window that does nothing by having it. A tab or a row is
/// chosen by that alone. The window itself never: that brings it forward, and tells the app nothing.
fn after(s: &Session, field: &Node) -> Option<Node> {
    let takes_it = |n: &&Node| {
        let role = n.control.role;
        // SAFETY: an ordinary call.
        let can = || unsafe { n.element.0.CurrentIsKeyboardFocusable() }.is_ok_and(|b| b.as_bool());
        (without("roles") || role.writes() || [Role::Checkbox, Role::Radio, Role::Popup, Role::Button].contains(&role))
            && n.key != field.key
            && (without("window") || focus::same_window(n, field))
            && can()
    };
    // Numbers are given in the order of the window.
    let next = |n: &&Node| (n.control.id.0 < field.control.id.0, n.control.id.0);
    s.nodes.values().filter(takes_it).min_by_key(next).cloned()
}

/// The field that was typed into last. What comes next as a key is meant for it.
pub(crate) struct Typed {
    field: Node,
    /// Its text was written as a whole.
    whole: bool,
    /// A key has gone to it since. It can have changed the text, or moved the focus on, as Tab does.
    keys: bool,
}

fn limit(until: Moment) -> std::time::Duration {
    quirks::LEAVES.min(clock::left(until))
}

/// Moves the focus from a field on to the next control and back into it. Whether its app has the text by that, and whether it
/// was tried. Nothing more is done once the person came.
fn hand_over(s: &Session, field: &Node, until: Moment) -> (bool, bool) {
    if without("left") {
        return (true, true);
    }
    let step =
        |to: &Node| if focus::is_theirs(field) { Err(No::CAME) } else { focus::within(to, limit(until)) };
    let Some(left) = after(s, field).filter(|_| focus::is_on(field)).map(|next| step(&next)) else {
        return (false, false);
    };
    let back = if left == Ok(true) && !without("back") { step(field) } else { Ok(false) };
    if [left, back].contains(&Err(No::CAME)) {
        ears::tell(s.pid, What::KeyWent);
    }
    (left == Ok(true), true)
}

/// Sets a field by `set`, so that its app takes the text where that can be done. While the person is in the app, and where no
/// other control takes the focus, the answer says that the app may not have it.
pub(crate) fn write(
    s: &mut Session,
    field: &Node,
    until: Moment,
    set: impl FnOnce() -> Result<Answer, No>,
) -> Result<Answer, No> {
    if !focus::is_theirs(field) && focus::within(field, limit(until)) == Err(No::CAME) {
        return Err(No::CAME);
    }
    let answer = set()?;
    // From here on the text is there, so nothing is "not done".
    let (has, tried) = if answer != Answer::Silent { hand_over(s, field, until) } else { (false, false) };
    s.typed = Some(Typed { field: field.clone(), whole: true, keys: false });
    if has {
        return Ok(answer);
    }
    ears::tell(s.pid, What::LeaveUnheard);
    // It was told to leave and hasn't come back: a message of the app's may be up.
    Ok(if tried && !without("silent") { Answer::Silent } else { answer })
}

/// Before anything else is done in the app: it gets what keys have changed in the field. If one has moved the focus on, it
/// has that already.
pub(crate) fn settle(s: &mut Session, until: Moment) {
    if let Some(typed) = s.typed.take().filter(|t| t.keys && !without("step"))
        && (without("gone") || focus::is_theirs(&typed.field) || focus::is_on(&typed.field))
        && !hand_over(s, &typed.field, until).0
    {
        ears::tell(s.pid, What::LeaveUnheard);
    }
}

/// Whether what was typed last is a whole text that no key has gone to since. The next key that edits is refused then, before
/// the front is borrowed for it.
pub(crate) fn is_fresh(s: &Session) -> bool {
    s.typed.as_ref().is_some_and(|t| t.whole && !t.keys && !without("fresh") && !without("whole"))
}

/// Before a key goes to the app in front, with the focus on `at`. One for the whole window, as Return is, finds the text handed
/// over. One that edits is refused after a whole text: the cursor needn't be behind it, and some fields select all whenever they
/// are entered, also when their window comes to the front.
pub(crate) fn before_key(
    s: &mut Session,
    at: Option<&Node>,
    for_window: bool,
    edits: bool,
    until: Moment,
) -> Result<(), No> {
    let on = at.filter(|n| n.control.role.writes() && is_one(n));
    match &s.typed {
        Some(t) if on.is_none_or(|n| n.key != t.field.key) => {
            if !t.keys && !without("strayed") {
                return Err(No::STRAYED);
            }
            s.typed = None;
        }
        Some(t) if t.whole && edits && !without("whole") => return Err(No::WHOLE),
        _ => {}
    }
    let Some(field) = on else { return Ok(()) };
    let typed = s.typed.get_or_insert_with(|| Typed { field: field.clone(), whole: false, keys: false });
    let changed = std::mem::replace(&mut typed.keys, true);
    if for_window && changed && !without("key") && !hand_over(s, field, until).0 {
        ears::tell(s.pid, What::LeaveUnheard);
    }
    Ok(())
}
