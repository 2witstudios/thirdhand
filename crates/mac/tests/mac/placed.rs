//! An app's windows, put where a test wants them, by what Accessibility says of them.

use std::ptr::NonNull;

use objc2_application_services::{AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, CGPoint, CGSize};

use super::form;

fn ask(el: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut got: *const CFType = std::ptr::null();
    // SAFETY: a name, and a place of ours to write to. What it gives is ours to let go of.
    unsafe {
        el.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut got));
        NonNull::new(got.cast_mut()).map(|got| CFRetained::from_raw(got))
    }
}

/// A window of this process, by a word of its title.
fn window(pid: u32, title: &str) -> CFRetained<AXUIElement> {
    form::wait(title, || {
        // SAFETY: a number.
        let all = ask(&*unsafe { AXUIElement::new_application(pid as i32) }, "AXWindows")?;
        // SAFETY: it is a list of windows, as its documentation says.
        let all = unsafe { CFRetained::cast_unchecked::<CFArray<AXUIElement>>(all) };
        all.iter().find(|w| {
            let named = ask(w, "AXTitle");
            named.is_some_and(|t| t.downcast_ref::<CFString>().is_some_and(|t| t.to_string().contains(title)))
        })
    })
}

/// Has its app use it from now on, without anybody touching it.
pub(crate) fn in_use(pid: u32, title: &str) {
    let yes = CFBoolean::new(true);
    // SAFETY: what it takes is a yes or no.
    unsafe { window(pid, title).set_attribute_value(&CFString::from_static_str("AXMain"), yes) };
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
