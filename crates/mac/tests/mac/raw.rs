//! A browser's button and windows by macOS's own calls and not thirdhand's, to see what goes wrong without it.

use std::ptr::NonNull;

use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType};

/// All its windows, into the Dock or out of it.
pub(crate) fn minimises(pid: i32, to: bool) {
    // SAFETY: takes any number, and what is given back belongs to us. The place for it is ours.
    let all = unsafe {
        let app = AXUIElement::new_application(pid);
        let mut out: *const CFType = std::ptr::null();
        let _ = app.copy_attribute_value(&CFString::from_static_str("AXWindows"), NonNull::from(&mut out));
        CFRetained::from_raw(NonNull::new(out.cast_mut()).expect("it tells no windows"))
    };
    let all = all.downcast::<CFArray>().unwrap();
    for n in 0..all.count() {
        // SAFETY: a list of windows, and one of those in it.
        unsafe {
            let window = &*all.value_at_index(n).cast::<AXUIElement>();
            let name = CFString::from_static_str("AXMinimized");
            let _ = window.set_attribute_value(&name, CFBoolean::new(to));
        }
    }
}

/// The first of this role with this word in its name.
pub(crate) fn find(pid: i32, role: &str, word: &str) -> Option<CFRetained<AXUIElement>> {
    // SAFETY: takes any number.
    let mut open = vec![unsafe { AXUIElement::new_application(pid) }];
    while let Some(el) = open.pop() {
        if text(&el, "AXRole").as_deref() == Some(role) && title(&el).contains(word) {
            return Some(el);
        }
        let Some(all) = get(&el, "AXChildren").and_then(|v| v.downcast::<CFArray>().ok()) else {
            continue;
        };
        for n in 0..all.count() {
            // SAFETY: a list of elements, and one of those in it, kept for longer than the list is.
            open.extend(unsafe {
                NonNull::new(all.value_at_index(n).cast_mut().cast()).map(|p| CFRetained::retain(p))
            });
        }
    }
    None
}

fn get(el: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    unsafe {
        let _ = el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

pub(crate) fn title(el: &AXUIElement) -> String {
    text(el, "AXTitle").or_else(|| text(el, "AXDescription")).unwrap_or_default()
}

fn text(el: &AXUIElement, name: &'static str) -> Option<String> {
    Some(get(el, name)?.downcast_ref::<CFString>()?.to_string()).filter(|t| !t.is_empty())
}

pub(crate) fn press(el: &AXUIElement) {
    // SAFETY: an action that every button and tab has.
    let _ = unsafe { el.perform_action(&CFString::from_static_str("AXPress")) };
}

/// What it is in, from itself up: each with its role and its address.
pub(crate) fn above(pid: i32, role: &str, word: &str) -> Vec<String> {
    let mut at = find(pid, role, word);
    let mut all = Vec::new();
    while let Some(el) = at.filter(|_| all.len() < 40) {
        let url = get(&el, "AXURL").and_then(|v| v.downcast::<objc2_core_foundation::CFURL>().ok());
        let url = url.map_or(String::new(), |u| format!(" {}", u.string().to_string()));
        all.push(format!("{}{url}", text(&el, "AXRole").unwrap_or_default()));
        at = get(&el, "AXParent").and_then(|v| v.downcast::<AXUIElement>().ok());
    }
    all
}
