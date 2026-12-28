//! Text fields of WPF. One that is bound to the app's data hands its text over only once the focus leaves it: set from
//! outside, it shows the new text, and its app saves the old. So the focus goes in first, and on to another control after.
//! Test: `app/windows/suite/bound.py`.

use engine::hands::{Answer, Moment, What};
use engine::view::Role;
use windows::Win32::UI::Accessibility::*;

use crate::read::Node;
use crate::session::Session;
use crate::{No, clock, ears, focus, pages, quirks};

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

/// The field that was typed into last. What comes next as a key is meant for it.
pub(crate) struct Typed {
    field: Node,
    /// No key has gone to it since its text was written.
    fresh: bool,
    /// The app doesn't have what the keys since then have changed.
    changed: bool,
    /// What is selected in it was meant to be: by a key, or it was so before the first one.
    selecting: bool,
}

fn limit(until: Moment) -> std::time::Duration {
    quirks::LEAVES.min(clock::left(until))
}

/// Moves the focus from a field on to the next control and back into it. Whether its app has the text by that, and whether it
/// was tried. Nothing more is done once the person came.
fn hand_over(s: &Session, field: &Node, until: Moment) -> (bool, bool) {
    let step =
        |to: &Node| if focus::is_theirs(field) { Err(No::CAME) } else { focus::older(to, limit(until)) };
    let Some(left) = after(s, field).filter(|_| focus::is_on(field)).map(|next| step(&next)) else {
        return (false, false);
    };
    let back = if left == Ok(true) { step(field) } else { Ok(false) };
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
    if !focus::is_theirs(field) && focus::older(field, limit(until)) == Err(No::CAME) {
        return Err(No::CAME);
    }
    let answer = set()?;
    // From here on the text is there, so nothing is "not done".
    let (has, tried) = if answer == Answer::Shown { hand_over(s, field, until) } else { (false, false) };
    s.typed = Some(Typed { field: field.clone(), fresh: true, changed: false, selecting: false });
    if has {
        return Ok(answer);
    }
    ears::tell(s.pid, What::LeaveUnheard);
    // It was told to leave and hasn't come back: a message of the app's may be up.
    Ok(if tried { Answer::Silent } else { answer })
}

/// Before anything else is done in the app: it gets what keys have changed in the field since. If the focus has gone on by a
/// key, as by Tab, it has that already.
pub(crate) fn settle(s: &mut Session, until: Moment) {
    if let Some(typed) = s.typed.take().filter(|t| t.changed)
        && (focus::is_theirs(&typed.field) || focus::is_on(&typed.field))
        && !hand_over(s, &typed.field, until).0
    {
        ears::tell(s.pid, What::LeaveUnheard);
    }
}

/// Before a key goes to the app in front, with the focus on `at`. One for the whole window, as Return is, finds the text handed
/// over. Any other goes to the end of what was written: some fields select all whenever they are entered, also when their
/// window comes to the front, and the key would replace it.
pub(crate) fn before_key(
    s: &mut Session,
    at: Option<&Node>,
    for_window: bool,
    selects: bool,
    until: Moment,
) -> Result<(), No> {
    let on = at.filter(|n| n.control.role.writes() && is_one(n));
    if s.typed.as_ref().is_some_and(|t| on.is_none_or(|n| n.key != t.field.key)) {
        if s.typed.as_ref().is_some_and(|t| t.fresh) {
            return Err(No::STRAYED);
        }
        s.typed = None;
    }
    let Some(field) = on else { return Ok(()) };
    if for_window && s.typed.as_ref().is_some_and(|t| t.changed) && !hand_over(s, field, until).0 {
        ears::tell(s.pid, What::LeaveUnheard);
    }
    let new = || Typed { field: field.clone(), fresh: false, changed: false, selecting: true };
    let typed = s.typed.get_or_insert_with(new);
    typed.fresh = typed.fresh && !to_the_end(s.pid, field);
    if !for_window {
        if typed.fresh {
            return Err(No::STRAYED);
        }
        if !typed.selecting && caret(field) == Some(Caret::All) {
            return Err(No::SELECTED);
        }
    }
    typed.changed = !for_window;
    typed.selecting = selects || for_window && typed.selecting;
    Ok(())
}

#[derive(PartialEq)]
enum Caret {
    End,
    All,
    Elsewhere,
}

fn caret(field: &Node) -> Option<Caret> {
    use TextPatternRangeEndpoint_End as End;
    use TextPatternRangeEndpoint_Start as Start;
    let text = field.element.can::<IUIAutomationTextPattern>(UIA_TextPatternId)?;
    // SAFETY: ordinary calls.
    unsafe {
        let (all, picked) = (text.DocumentRange().ok()?, text.GetSelection().ok()?.GetElement(0).ok()?);
        let is = |mine, its| picked.CompareEndpoints(mine, &all, its).ok().map(|n| n == 0);
        Some(match (is(Start, End)?, is(Start, Start)? && is(End, End)?) {
            (true, _) => Caret::End,
            (_, true) => Caret::All,
            _ => Caret::Elsewhere,
        })
    }
}

/// Puts the cursor behind the text. A field can select all a moment after it was entered, so it has to stay there.
fn to_the_end(pid: u32, field: &Node) -> bool {
    let mut stayed = false;
    ears::until(pid, quirks::FRONT, || {
        if caret(field) == Some(Caret::End) {
            return std::mem::replace(&mut stayed, true);
        }
        stayed = false;
        if let Some(all) = pages::all_text(field) {
            // SAFETY: ordinary calls on a range of our own.
            let _ = unsafe {
                all.MoveEndpointByRange(TextPatternRangeEndpoint_Start, &all, TextPatternRangeEndpoint_End)
                    .and_then(|()| all.Select())
            };
        }
        false
    })
}
