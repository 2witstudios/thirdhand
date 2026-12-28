//! The system's message boxes, read by their windows. A box that an app shows while it still handles a request of UI
//! Automation, as when a tick brings it up, keeps UI Automation from reading it: each look ended after 5 s with nothing, and
//! nobody could press its button. Test: `app/windows/suite/boxes.py`.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

use engine::view::{Control, Id, Role};
use windows::Win32::UI::WindowsAndMessaging::{BS_DEFPUSHBUTTON, BS_TYPEMASK, WS_DISABLED};
use windows::core::Result;

use crate::desk::{self, class, id_in_parent, inside, shown, style};
use crate::lock;
use crate::read::{Node, bare};
use crate::uia::Element;

/// The numbers a message box gives its buttons, from OK to Continue.
const ANSWERS: std::ops::RangeInclusive<usize> = 1..=11;
/// No more of a text is read.
const LONGEST: usize = 1000;

/// What is in a message box: texts, and buttons that answer it. Nothing if there is anything else, or if not all can be
/// known, such as a very long text. Then it is an app's own dialog, or may be, and is read as any window.
pub(crate) fn read(window: isize) -> Option<Vec<Node>> {
    if class(window) != "#32770" {
        return None;
    }
    let mut all = vec![node(window, Role::Dialog)];
    for part in inside(window) {
        let role = match &*class(part) {
            "Static" => Role::Text,
            "Button"
                if style(part) as i32 & BS_TYPEMASK <= BS_DEFPUSHBUTTON
                    && ANSWERS.contains(&id_in_parent(part)) =>
            {
                Role::Button
            }
            _ => return None,
        };
        all.push(node(part, role));
        if !shown(part) || all.iter().any(|n| n.control.words().encode_utf16().count() > LONGEST) {
            return None;
        }
    }
    // The picture is a text that says nothing.
    all.retain(|n| n.control.role != Role::Text || !n.control.value.is_empty());
    all.iter().any(|n| n.control.role == Role::Button).then_some(all)
}

/// How many an app shows now.
pub(crate) fn how_many(app: u32) -> usize {
    desk::windows().into_iter().filter(|w| w.pid == app && read(w.handle).is_some()).count()
}

/// The apps that may still be at a request of ours, until they answer another.
static ASKED: Mutex<BTreeSet<u32>> = Mutex::new(BTreeSet::new());

/// Makes a request to an app, which may answer it only once a box is closed. The request ends before that, by its time limit.
pub(crate) fn asking(app: u32, request: impl FnOnce() -> Option<Result<()>>) -> Option<Result<()>> {
    lock(&ASKED).insert(app);
    let answer = request();
    if !matches!(answer, Some(Err(_))) {
        answered(app);
    }
    answer
}

pub(crate) fn answered(app: u32) {
    lock(&ASKED).remove(&app);
}

/// Whether an app is at a request of ours until a box is closed. Its other windows can't be read then.
pub(crate) fn hold_up(app: u32) -> bool {
    let asked = lock(&ASKED).contains(&app);
    asked && how_many(app) > 0
}

fn node(window: isize, role: Role) -> Node {
    let (text, style) = (desk::title(window), style(window));
    let (label, value) = match role {
        Role::Text => (String::new(), text),
        // The letter after it is the one that Alt presses.
        Role::Button => (text.replace('&', ""), String::new()),
        _ => (text, String::new()),
    };
    let (disabled, depth) = (style & WS_DISABLED.0 != 0, u8::from(role != Role::Dialog));
    let control = Control { role, label, value, disabled, depth, ..Control::default() };
    // UI Automation has this number for a window too, and finds the box once more inside the one it belongs to.
    Node { key: (vec![42, window as i32], 0), window, ..bare(&Element(None), control, window) }
}

/// The same control as it is now, if its box still asks what it did when it was `seen`.
pub(crate) fn again(node: &Node, seen: &HashMap<Id, Node>) -> Option<Node> {
    let window = if node.control.role == Role::Dialog { node.window } else { desk::parent(node.window)? };
    let is = |n: &Node, o: &Node| o.key == n.key && o.control.words() == n.control.words();
    let now = read(window)?;
    let same = now.iter().all(|n| seen.values().any(|o| is(n, o)));
    now.into_iter().find(|n| same && n.key == node.key)
}
