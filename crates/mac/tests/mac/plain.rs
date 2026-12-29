//! What an app tells by itself, asked with macOS's own calls and without the hands.

use std::ptr::NonNull;

use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType};

pub(super) fn get(el: &AXUIElement, name: &str) -> Result<CFRetained<CFType>, AXError> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    unsafe {
        let error = el.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)).ok_or(error)
    }
}

pub(super) fn text(el: &AXUIElement, name: &str) -> Option<String> {
    Some(get(el, name).ok()?.downcast_ref::<CFString>()?.to_string())
}

fn inside(el: &AXUIElement) -> Vec<CFRetained<AXUIElement>> {
    let Some(all) = get(el, "AXChildren").ok().and_then(|all| all.downcast::<CFArray>().ok()) else {
        return Vec::new();
    };
    // SAFETY: a list of elements, and each is kept for longer than the list is.
    let at = |n| unsafe {
        NonNull::new(all.value_at_index(n).cast_mut().cast()).map(|p| CFRetained::<AXUIElement>::retain(p))
    };
    (0..all.count()).filter_map(at).collect()
}

/// Whether anything in its windows says this, and how many things there are listed though they are gone.
pub(super) fn says(pid: i32, what: &str) -> (bool, usize) {
    // SAFETY: takes any number.
    let mut open = vec![(unsafe { AXUIElement::new_application(pid) }, 0)];
    let (mut found, mut gone) = (false, 0);
    while let Some((el, deep)) = open.pop() {
        gone += usize::from(get(&el, "AXRole").is_err_and(|e| e == AXError::InvalidUIElement));
        let names = ["AXValue", "AXDescription", "AXTitle"];
        found |= names.iter().any(|name| text(&el, name).is_some_and(|t| t.contains(what)));
        if deep < 40 && text(&el, "AXRole").is_none_or(|role| role != "AXMenuBar") {
            open.extend(inside(&el).into_iter().map(|el| (el, deep + 1)));
        }
    }
    (found, gone)
}
