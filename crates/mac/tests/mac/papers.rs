//! Trial: what tells a page that is a paper from a page that shows one. It only asks and prints.

use std::ptr::NonNull;

use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFNumber, CFRetained, CFString, CFType, CFURL};

fn get(el: &AXUIElement, name: &str) -> Result<CFRetained<CFType>, i32> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: the place is ours to write to, and what it is given belongs to us.
    unsafe {
        let error = el.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p)).ok_or(error.0)
    }
}

fn names(el: &AXUIElement) -> Vec<String> {
    let mut out: *const CFArray = std::ptr::null();
    // SAFETY: as above, and it is a list of names.
    unsafe {
        let _ = el.copy_attribute_names(NonNull::from(&mut out));
        let Some(p) = NonNull::new(out.cast_mut()) else { return Vec::new() };
        let all = CFRetained::cast_unchecked::<CFArray<CFString>>(CFRetained::from_raw(p));
        all.iter().map(|n| n.to_string()).collect()
    }
}

fn told(value: &CFType) -> Option<String> {
    if let Some(s) = value.downcast_ref::<CFString>() {
        Some(format!("{:?}", s.to_string()))
    } else if let Some(u) = value.downcast_ref::<CFURL>() {
        Some(u.string().to_string())
    } else if let Some(b) = value.downcast_ref::<CFBoolean>() {
        Some(b.as_bool().to_string())
    } else if let Some(n) = value.downcast_ref::<CFNumber>() {
        n.as_f64().map(|n| n.to_string())
    } else if let Some(v) = value.downcast_ref::<AXValue>() {
        // SAFETY: it only says of what sort it is.
        (unsafe { v.r#type() } == AXValueType::AXError).then(|| "error".into())
    } else if let Some(list) = value.downcast_ref::<CFArray>() {
        Some(format!("{} things", list.count()))
    } else {
        Some(format!("{value:?}").chars().take(90).collect())
    }
}

fn kids(el: &AXUIElement) -> Vec<CFRetained<AXUIElement>> {
    let Some(all) = get(el, "AXChildren").ok().and_then(|v| v.downcast::<CFArray>().ok()) else {
        return Vec::new();
    };
    // SAFETY: a list of elements, and each kept for longer than the list is.
    (0..all.count())
        .filter_map(|n| unsafe {
            NonNull::new(all.value_at_index(n).cast_mut().cast()).map(|p| CFRetained::retain(p))
        })
        .collect()
}

fn role(el: &AXUIElement) -> String {
    get(el, "AXRole").ok().and_then(|v| told(&v)).unwrap_or_default()
}

/// Each thing from the first page down, with all that it says of itself, and whether anything there says "Inner paper".
pub(super) fn print(pid: i32, loud: bool) -> bool {
    let mut found = false;
    // SAFETY: takes any number.
    let mut open = vec![(unsafe { AXUIElement::new_application(pid) }, 0, false)];
    let mut told_of = 0;
    while let Some((el, deep, within)) = open.pop() {
        let role = role(&el);
        let within = within || role.contains("AXWebArea");
        let says =
            |name| get(&el, name).ok().and_then(|v| told(&v)).is_some_and(|v| v.contains("Inner paper"));
        found |= says("AXValue") || says("AXDescription") || says("AXTitle");
        if loud && within && told_of < 40 {
            told_of += 1;
            let mark =
                get(&el, "AXStartTextMarker").map_or_else(|e| format!("error {e}"), |m| format!("{m:?}"));
            let up = get(&el, "AXParent").ok().and_then(|p| p.downcast::<AXUIElement>().ok());
            println!("       {}{role} in {:?}, mark {mark}", "  ".repeat(deep), up.map(|u| self::role(&u)));
            let all: Vec<String> = names(&el)
                .iter()
                .filter(|n| {
                    !matches!(
                        n.as_str(),
                        "AXRole"
                            | "AXParent"
                            | "AXPosition"
                            | "AXSize"
                            | "AXFrame"
                            | "AXWindow"
                            | "AXTopLevelUIElement"
                    )
                })
                .map(|n| {
                    format!(
                        "{}={}",
                        n.trim_start_matches("AX"),
                        get(&el, n).ok().and_then(|v| told(&v)).unwrap_or("-".into())
                    )
                })
                .collect();
            println!(
                "       {}  {}",
                "  ".repeat(deep),
                all.join(" ").chars().take(1500).collect::<String>()
            );
        }
        if deep < 30 && role != "\"AXMenuBar\"" {
            open.extend(kids(&el).into_iter().rev().map(|k| (k, deep + 1, within)));
        }
    }
    found
}
