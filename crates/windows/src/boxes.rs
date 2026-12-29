//! The system's message boxes, read by their windows. A box that an app shows while it still handles a request of UI
//! Automation, as when a tick brings it up, keeps UI Automation from reading it: each look ended after 5 s with nothing, and
//! nobody could press its button. Test: `app/windows/suite/boxes.py`.

use std::collections::HashMap;
use std::sync::mpsc::channel;

use engine::hands::Moment;
use engine::view::{Control, Id, Role};
use windows::Win32::System::SystemServices::{SS_ICON, SS_LEFT, SS_TYPEMASK};
use windows::Win32::UI::WindowsAndMessaging::{BS_DEFPUSHBUTTON, WS_DISABLED};

use crate::desk::{self, class, id_in_parent, inside, shown, style};
use crate::read::{Node, bare};
use crate::uia::Element;
use crate::{clock, menus, quirks};

/// The numbers a message box gives its buttons, from OK to Continue.
const ANSWERS: std::ops::RangeInclusive<usize> = 1..=11;
/// No more of a text is read.
const LONGEST: usize = 1000;

/// What a message box is made of: one plain text, a picture or none, and buttons that answer it. Nothing if anything differs,
/// or can't be known, as a very long text. Then it is an app's own dialog, or may be, and is read as any window: what one
/// draws itself may be the warning, and nobody would hear that it is left out.
pub(crate) fn read(window: isize) -> Option<Vec<Node>> {
    if class(window) != "#32770" {
        return None;
    }
    let (mut all, mut pictures) = (vec![node(window, window, Role::Dialog)], 0);
    for part in inside(window) {
        // A button that shows a picture or draws itself has more of its own there than that it is the default one.
        let (own, drawn) = (style(part) as u16, style(part) & SS_TYPEMASK.0);
        let role = match &*class(part) {
            _ if !shown(part) => return None,
            "Button" if own <= BS_DEFPUSHBUTTON as u16 && ANSWERS.contains(&id_in_parent(part)) => {
                Role::Button
            }
            "Static" if drawn == SS_LEFT.0 => Role::Text,
            "Static" if drawn == SS_ICON.0 && desk::title(part).is_empty() => {
                pictures += 1;
                continue;
            }
            _ => return None,
        };
        all.push(node(part, window, role));
    }
    let long = |n: &Node| n.control.words().encode_utf16().count() > LONGEST;
    let texts: Vec<_> = all.iter().filter(|n| n.control.role == Role::Text).collect();
    let whole = texts.len() == 1 && !texts[0].control.value.is_empty() && all.len() > 2;
    (whole && pictures < 2 && !all.iter().any(long)).then_some(all)
}

/// How many an app shows now.
pub(crate) fn how_many(app: u32) -> usize {
    desk::windows().into_iter().filter(|w| w.pid == app && read(w.handle).is_some()).count()
}

/// What this says, done on another thread and waited for no longer than until then. An app that asks something in a message box
/// meanwhile answers only once that is closed, so then nothing is said either.
pub(crate) fn waited<T: Send + 'static>(
    app: u32,
    until: Moment,
    does: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let ((tell, told), before) = (channel(), how_many(app));
    std::thread::spawn(move || drop(tell.send(does())));
    loop {
        let said = told.recv_timeout(quirks::UNANNOUNCED.min(clock::left(until)));
        if said.is_ok() || clock::left(until).is_zero() || how_many(app) > before {
            return said.ok();
        }
    }
}

fn node(window: isize, within: isize, role: Role) -> Node {
    let text = desk::title(window);
    let (label, value) = match role {
        Role::Text => (String::new(), text),
        // The letter after it is the one that Alt presses.
        Role::Button => (menus::shown(&text), String::new()),
        _ => (text, String::new()),
    };
    // With another box over it nobody can answer this one, and only the box says so, not its buttons.
    let disabled = [window, within].iter().any(|w| style(*w) & WS_DISABLED.0 != 0);
    let depth = u8::from(role != Role::Dialog);
    let control = Control { role, label, value, disabled, depth, ..Control::default() };
    // UI Automation has this number for a window too, and finds the box once more inside the one it belongs to.
    Node { key: (vec![42, window as i32], 0), window, ..bare(&Element(None), control, within) }
}

/// The same control as it is now, if its box still asks what it did when it was `seen`.
pub(crate) fn again(node: &Node, seen: &HashMap<Id, Node>) -> Option<Node> {
    let now = read(node.host)?;
    let was = |n: &Node| seen.values().any(|o| o.key == n.key && o.control.words() == n.control.words());
    // What was there and is gone changes the question, too.
    let before = seen.values().filter(|o| o.host == node.host).count();
    let same = before == now.len() && now.iter().all(was);
    now.into_iter().find(|n| same && n.key == node.key)
}

#[cfg(test)]
#[path = "../tests/unit/boxes.rs"]
mod tests;
