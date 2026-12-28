//! Which processes the parts of an app's windows belong to. From macOS 27.3 a person allows single apps, and what another
//! process shows in an app's window may not be covered by that.

use std::collections::BTreeMap;
use std::ptr::{NonNull, null};

use objc2_app_kit::NSRunningApplication;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType};

fn get(el: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = null();
    // SAFETY: `out` is ours to write to, and what it is given belongs to us.
    unsafe {
        let _ = el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out));
        NonNull::new(out.cast_mut()).map(|p| CFRetained::from_raw(p))
    }
}

fn count(el: &AXUIElement, deep: u32, all: &mut BTreeMap<i32, usize>) {
    let mut pid = 0;
    // SAFETY: `pid` is ours to write to.
    let _ = unsafe { el.pid(NonNull::from(&mut pid)) };
    *all.entry(pid).or_default() += 1;
    let Some(inside) = get(el, "AXChildren").and_then(|v| v.downcast::<CFArray>().ok()) else { return };
    // SAFETY: Accessibility gives arrays of CF objects only, and each is looked at before it is used.
    let inside: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(inside) };
    for el in inside.iter().filter_map(|e| e.downcast::<AXUIElement>().ok()).filter(|_| deep > 0).take(60) {
        count(&el, deep - 1, all);
    }
}

/// Says of the window in use how many of its parts are whose.
pub(super) fn says(what: &str, app: i32) {
    // SAFETY: takes any number.
    let app = unsafe { AXUIElement::new_application(app) };
    let window = get(&app, "AXFocusedWindow");
    let mut all = BTreeMap::new();
    if let Some(window) = window.and_then(|w| w.downcast::<AXUIElement>().ok()) {
        count(&window, 8, &mut all);
    }
    let name = |pid| {
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid);
        app.and_then(|a| a.bundleIdentifier()).map_or("no app".to_owned(), |key| key.to_string())
    };
    let all: Vec<_> = all.into_iter().map(|(pid, n)| format!("{n} of {}", name(pid))).collect();
    println!("       {what}: {}", all.join(", "));
}
