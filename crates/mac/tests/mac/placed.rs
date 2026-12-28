//! An app's windows, put where a test wants them, by what Accessibility says of them.

use std::ptr::NonNull;
use std::time::Duration;

use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CGPoint, CGSize};

use mac_hands::clock;

use super::form;

/// What this says of itself by that name, if anything.
pub(crate) fn ask(el: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut got: *const CFType = std::ptr::null();
    // SAFETY: a name, and a place of ours to write to. What it gives is ours to let go of.
    unsafe {
        el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut got));
        NonNull::new(got.cast_mut()).map(|got| CFRetained::from_raw(got))
    }
}

/// A window of this process, by a word of its title. After 5 s without it, this prints what the app names instead.
pub(crate) fn window(pid: u32, title: &str) -> CFRetained<AXUIElement> {
    let late = clock::now() + Duration::from_secs(5);
    let mut says = Some(());
    form::wait(title, || {
        // SAFETY: a number.
        let all = ask(&*unsafe { AXUIElement::new_application(pid as i32) }, "AXWindows");
        let now = clock::now() > late && says.take().is_some();
        if now {
            println!("       no window {title:?} of {pid} yet: {all:?}");
        }
        // SAFETY: it is a list of windows, as its documentation says.
        let all = unsafe { CFRetained::cast_unchecked::<CFArray<AXUIElement>>(all?) };
        all.iter().find(|w| {
            let named = ask(w, "AXTitle").and_then(|t| Some(t.downcast_ref::<CFString>()?.to_string()));
            if now {
                println!("       it names {named:?}");
            }
            named.is_some_and(|t| t.contains(title))
        })
    })
}

/// Has its app use it from now on, without anybody touching it.
pub(crate) fn in_use(pid: u32, title: &str) {
    tell(&window(pid, title), "AXMain", true);
}

/// Tells a window to be so, or no longer: each of these takes a yes or no.
pub(crate) fn tell(window: &AXUIElement, what: &'static str, yes: bool) {
    // SAFETY: what it takes is a yes or no.
    let said = unsafe { window.set_attribute_value(&CFString::from_static_str(what), CFBoolean::new(yes)) };
    println!("       {what} {yes}: {}", said.0);
}

/// Whether keys to this process go to that window, as it says itself.
pub(crate) fn has_keys(pid: u32, window: &AXUIElement) -> bool {
    // SAFETY: a number.
    let app = unsafe { AXUIElement::new_application(pid as i32) };
    ask(&app, "AXFocusedWindow").is_some_and(|w| w.downcast_ref::<AXUIElement>() == Some(window))
}

/// The same window put here, at a size of 495 by 500, and its middle.
pub(crate) fn placed(pid: u32, title: &str, x: f64) -> CGPoint {
    let window = window(pid, title);
    let (mut at, mut size) = (CGPoint::new(x, 40.0), CGSize::new(495.0, 500.0));
    // SAFETY: each value is made of what its type says.
    unsafe {
        let size = AXValue::new(AXValueType::CGSize, NonNull::from(&mut size).cast()).unwrap();
        let at = AXValue::new(AXValueType::CGPoint, NonNull::from(&mut at).cast()).unwrap();
        // Twice: what it may have depends on where it stands.
        for _ in 0..2 {
            window.set_attribute_value(&CFString::from_static_str("AXSize"), &size);
            window.set_attribute_value(&CFString::from_static_str("AXPosition"), &at);
        }
    }
    CGPoint::new(x + 247.0, 330.0)
}
