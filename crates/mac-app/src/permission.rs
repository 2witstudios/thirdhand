//! Asking the person for the permission to use other apps.

use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: &'static CFString;
    fn AXIsProcessTrustedWithOptions(options: &CFDictionary) -> u8;
}

/// Has macOS put up its own window about it, with a button that leads to the switch in System Settings. It doesn't wait
/// for the person.
pub fn ask() {
    // SAFETY: a constant of Apple's, the one key this takes, with the yes or no that it wants.
    unsafe {
        let options = CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(true)]);
        AXIsProcessTrustedWithOptions(options.as_opaque());
    }
}
