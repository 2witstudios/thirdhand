//! The system's message boxes, read by their windows. A box that an app shows while it still handles a request of UI
//! Automation, as when a tick brings it up, keeps UI Automation from reading it: each look ended after 5 s with nothing, and
//! nobody could press its button. Test: `app/windows/suite/boxes.py`.

use engine::view::{Control, Role};
use windows::Win32::UI::WindowsAndMessaging::{BS_DEFPUSHBUTTON, WS_DISABLED};

use crate::desk;
use crate::read::{Node, bare};
use crate::uia::Element;

/// What is in it. Nothing if it isn't one: they have texts and buttons to press, and no more.
pub(crate) fn read(window: isize) -> Option<Vec<Node>> {
    if desk::class(window) != "#32770" {
        return None;
    }
    let mut all = vec![node(window, Role::Dialog)];
    for part in desk::inside(window).into_iter().filter(|p| desk::shown(*p)) {
        let role = match &*desk::class(part) {
            "Static" => Role::Text,
            "Button" if desk::style(part) & 0xF <= BS_DEFPUSHBUTTON as u32 => Role::Button,
            _ => return None,
        };
        all.push(node(part, role));
    }
    // The picture is a text that says nothing.
    all.retain(|n| n.control.role != Role::Text || !n.control.value.is_empty());
    (all.len() > 1).then_some(all)
}

fn node(window: isize, role: Role) -> Node {
    let (text, style) = (desk::title(window), desk::style(window));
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

/// The same control as it is now.
pub(crate) fn again(node: &Node) -> Option<Node> {
    let window = if node.control.role == Role::Dialog { node.window } else { desk::parent(node.window)? };
    read(window)?.into_iter().find(|n| n.key == node.key)
}
