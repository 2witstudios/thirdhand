//! What the system says: whose the keyboard is, and which combinations of keys it has a use for.

use std::ptr::NonNull;

use mac_hands::question::summon;
use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};

/// Whose keyboard it is.
pub(crate) fn has_the_keys() -> Option<i32> {
    // SAFETY: takes nothing.
    let all = unsafe { AXUIElement::new_system_wide() };
    let mut out: *const CFType = std::ptr::null();
    let name = CFString::from_static_str("AXFocusedApplication");
    // SAFETY: the name outlives the call, and the place is ours.
    let said = unsafe { all.copy_attribute_value(&name, NonNull::from(&mut out)) };
    // SAFETY: we own what a call named "copy" gives.
    let app = NonNull::new(out.cast_mut()).map(|p| unsafe { CFRetained::from_raw(p) });
    let app = app.filter(|_| said == AXError::Success)?.downcast::<AXUIElement>().ok()?;
    let mut pid = 0;
    // SAFETY: the place is ours.
    unsafe { app.pid(NonNull::from(&mut pid)) };
    Some(pid)
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn CopySymbolicHotKeys(out: *mut *const CFArray) -> i32;
}

/// macOS has no use of its own for the combination, on or off.
pub(crate) fn combination_is_free() {
    let mut out: *const CFArray = std::ptr::null();
    // SAFETY: the place is ours.
    assert_eq!(unsafe { CopySymbolicHotKeys(&raw mut out) }, 0);
    // SAFETY: we own what a call named "copy" gives, and it is a list of such dictionaries.
    let all: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(CFRetained::from_raw(NonNull::new(out.cast_mut()).unwrap())) };
    let known = all.iter().filter_map(|k| {
        let number = |name| k.get(&CFString::from_static_str(name))?.downcast_ref::<CFNumber>()?.as_i64();
        Some((number("kHISymbolicHotKeyCode")?, number("kHISymbolicHotKeyModifiers")?))
    });
    let known: Vec<_> = known.collect();
    println!(
        "       macOS has {} combinations; with Space: {:x?}",
        known.len(),
        known.iter().filter(|k| k.0 == 49).collect::<Vec<_>>()
    );
    assert!(known.len() > 20, "that can't be all");
    assert!(!known.contains(&(summon::SPACE.into(), summon::WITH.into())), "macOS uses it");
    println!("ok     macOS has no use for {}", summon::KEYS);
}
